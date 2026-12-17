"""Verify pinned Git checkouts without recursively running Git for every gitlink."""
import argparse
import concurrent.futures
import json
import os
from pathlib import Path, PurePosixPath
import stat
import subprocess
import sys
import tempfile


def git_environment():
    # Caller-provided Git variables can redirect the repository or index.
    env = {key: value for key, value in os.environ.items() if not key.upper().startswith("GIT_")}
    env.update(GIT_OPTIONAL_LOCKS="0", GIT_CONFIG_NOSYSTEM="1",
               GIT_CONFIG_GLOBAL=os.devnull, GIT_ATTR_NOSYSTEM="1", GIT_TERMINAL_PROMPT="0",
               GIT_NO_LAZY_FETCH="1")
    return env


def git_command(repo, *args):
    return ["git", "-c", "core.fsmonitor=false", "-c", "core.longpaths=true", "-c", "core.autocrlf=false",
            "-c", "core.attributesFile=", "-c", "core.excludesFile=",
            "-c", "core.hooksPath=", "--git-dir", str(repo / ".git"),
            "--work-tree", str(repo), *args]


def is_reparse(path):
    info = path.lstat()
    return stat.S_ISLNK(info.st_mode) or bool(getattr(info, "st_file_attributes", 0) & stat.FILE_ATTRIBUTE_REPARSE_POINT)


def check_path(checkout, repo):
    current = checkout
    for part in repo.relative_to(checkout).parts:
        current = current / part
        if os.path.lexists(current) and is_reparse(current):
            raise RuntimeError(f"Linked checkout directory: {current}")


def validate_git_directory(checkout, repo):
    check_path(checkout, repo)
    metadata = repo / ".git"
    if not metadata.is_dir() or is_reparse(metadata) or (metadata / "commondir").exists():
        raise RuntimeError("Expected a standalone Git directory")
    config = metadata / "config"
    if not config.is_file() or is_reparse(config):
        raise RuntimeError("Invalid Git configuration file")
    result = subprocess.run(["git", "config", "--file", str(config), "--no-includes", "--null", "--list"],
                            stdout=subprocess.PIPE, stderr=subprocess.PIPE, env=git_environment())
    if result.returncode:
        raise RuntimeError("Could not read local Git configuration")
    for record in result.stdout.split(b"\0"):
        key = record.split(b"\n", 1)[0].lower()
        if (key.startswith((b"include.", b"includeif.", b"filter.", b"extensions."))
                or key in (b"core.worktree", b"diff.external")
                or (key.startswith(b"diff.") and key.endswith((b".command", b".textconv")))):
            raise RuntimeError("Unsupported Git configuration: " + key.decode("utf-8", "replace"))


def git(repo, *args, quiet=False):
    result = subprocess.run(
        git_command(repo, *args), stdout=subprocess.PIPE, stderr=subprocess.PIPE, env=git_environment(),
    )
    if result.returncode and not (quiet and result.returncode == 1):
        raise RuntimeError(result.stderr.decode("utf-8", "replace").strip() or f"git {args[0]} failed")
    return result


def indexed_gitlinks(repo):
    links, pending = [], b""
    # Drain stdout while keeping stderr off the pipe to avoid a full-pipe deadlock.
    with tempfile.TemporaryFile() as errors:
        process = subprocess.Popen(git_command(repo, "ls-files", "--stage", "-v", "-z"),
                                   stdout=subprocess.PIPE, stderr=errors, env=git_environment())
        try:
            with process.stdout:
                while chunk := process.stdout.read(1024 * 1024):
                    records = (pending + chunk).split(b"\0")
                    pending = records.pop()
                    for record in records:
                        if not record.startswith(b"H "):
                            raise RuntimeError("Hidden or unmerged index entry")
                        if record.startswith(b"H 160000 "):
                            header, name = record.split(b"\t", 1)
                            _, _, revision, stage = header.split()
                            if stage != b"0":
                                raise RuntimeError("Unmerged gitlink")
                            links.append((os.fsdecode(name), revision.decode("ascii")))
        finally:
            code = process.wait()
        errors.seek(0)
        error = errors.read()
    if code or pending:
        raise RuntimeError(error.decode("utf-8", "replace").strip() or "Could not read Git index")
    return links


def verify_repo(checkout, key, expected, pins):
    repo = checkout.joinpath(*PurePosixPath(key).parts)
    validate_git_directory(checkout, repo)
    actual = git(repo, "rev-parse", "--verify", "HEAD").stdout.decode().strip()
    if actual != expected:
        raise RuntimeError(f"Expected {expected}, found {actual}")
    # The cached comparison catches staged gitlinks hidden by ignore-submodules=all.
    if git(repo, "diff", "--cached", "--quiet", "--no-ext-diff", "--no-textconv",
           "--ignore-submodules=none", "--", quiet=True).returncode:
        raise RuntimeError("Staged changes")
    status = git(repo, "status", "--porcelain=v1", "-z", "--ignore-submodules=all", "--untracked-files=normal").stdout
    if status:
        raise RuntimeError("Local changes: " + status[:250].decode("utf-8", "replace").replace("\0", " "))
    matched = set()
    for name, revision in indexed_gitlinks(repo):
        path = PurePosixPath(key, name)
        if path.is_absolute() or ".." in path.parts or "\\" in name or ":" in name:
            raise RuntimeError("Invalid gitlink path")
        child_key = path.as_posix()
        if child_key in pins:
            if pins[child_key] != revision:
                raise RuntimeError(f"Gitlink does not match manifest: {child_key}")
            matched.add(child_key)
        else:
            # Chromium also has optional gitlinks absent from this platform's DEPS.
            # An uninitialized directory is safe only while absent or empty.
            child = checkout.joinpath(*path.parts)
            check_path(checkout, child)
            if os.path.lexists(child):
                if is_reparse(child) or not child.is_dir() or any(child.iterdir()):
                    raise RuntimeError(f"Unlisted gitlink has a worktree: {child_key}")
    return matched


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--checkout", type=Path, required=True)
    parser.add_argument("--manifest", type=Path, required=True)
    parser.add_argument("--revision", required=True)
    parser.add_argument("--jobs", type=int, default=4)
    args = parser.parse_args()
    if not 1 <= args.jobs <= 8:
        parser.error("jobs must be between 1 and 8")
    args.checkout = args.checkout.resolve()
    manifest = json.loads(args.manifest.read_text(encoding="utf-8-sig"))
    pins = {key: value["rev"] for key, value in manifest.items() if value.get("url")}
    pins["src"] = args.revision
    for key, revision in pins.items():
        path = PurePosixPath(key)
        if (path.is_absolute() or ".." in path.parts or "\\" in key or ":" in key
                or path.as_posix() != key or (not key.startswith("src/") and key != "src")):
            raise ValueError(f"Invalid manifest path: {key}")
        if not isinstance(revision, str) or len(revision) != 40 or any(c not in "0123456789abcdef" for c in revision):
            raise ValueError(f"Invalid revision for {key}")
    if len(pins) < 2:
        raise ValueError("Manifest contains no dependencies")
    errors, matched = [], set()
    with concurrent.futures.ThreadPoolExecutor(max_workers=args.jobs) as pool:
        tasks = {pool.submit(verify_repo, args.checkout, key, rev, pins): key for key, rev in pins.items()}
        for count, task in enumerate(concurrent.futures.as_completed(tasks), 1):
            try:
                matched.update(task.result())
            except (OSError, RuntimeError, subprocess.SubprocessError) as error:
                errors.append(f"{tasks[task]}: {error}")
            if count % 25 == 0 or count == len(tasks):
                print(f"Verified {count}/{len(tasks)} checkouts", flush=True)
    missing = set(pins) - {"src"} - matched
    if missing:
        errors.append("Manifest entries without a matching parent gitlink: " + ", ".join(sorted(missing)))
    if errors:
        print("\n".join(sorted(errors)), file=sys.stderr)
        return 1
    print("Chromium checkouts and gitlinks match the pinned manifest.")
    return 0


if __name__ == "__main__":
    try:
        sys.exit(main())
    except (OSError, ValueError, KeyError) as error:
        print(error, file=sys.stderr)
        sys.exit(1)
