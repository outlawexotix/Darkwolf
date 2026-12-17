"""Stage the managed Darkwolf source overlays without overwriting local edits."""

import hashlib
import json
import os
from pathlib import Path, PurePosixPath
import shutil

ROOT = Path(__file__).resolve().parents[1]
SOURCE = ROOT / "darkwolf"
DESTINATION = ROOT / "chromium" / "src" / "darkwolf"
SKIP = {".git", "target", "node_modules", "__pycache__"}


def digest(path):
    return hashlib.sha256(path.read_bytes()).hexdigest().upper()


def valid_relative(name):
    path = PurePosixPath(name)
    return bool(name) and not path.is_absolute() and "\\" not in name and ":" not in name and all(
        part not in {".", ".."} for part in path.parts
    )


def sync(name):
    source, destination = SOURCE / name, DESTINATION / name
    marker = destination / ".darkwolf-overlay.json"
    if not source.is_dir():
        raise RuntimeError(f"Missing overlay: {source}")
    previous = {}
    if destination.exists():
        if not marker.is_file():
            raise RuntimeError(f"Unmanaged overlay directory: {destination}")
        previous = json.loads(marker.read_text(encoding="utf-8-sig"))["files"]
        for relative, expected in previous.items():
            if not valid_relative(relative):
                raise RuntimeError(f"Invalid overlay manifest entry: {relative}")
            target = destination / relative
            if not target.is_file() or digest(target) != expected.upper():
                raise RuntimeError(f"Managed overlay file changed: {target}")

    files = {}
    for directory, dirs, names in os.walk(source):
        dirs[:] = [item for item in dirs if item not in SKIP]
        for item in dirs:
            if (Path(directory) / item).is_symlink():
                raise RuntimeError(f"Overlay directory is a symlink: {item}")
        for item in names:
            file = Path(directory) / item
            relative = file.relative_to(source).as_posix()
            if file.is_symlink() or not valid_relative(relative) or relative == marker.name:
                raise RuntimeError(f"Invalid overlay file: {file}")
            target = destination / relative
            if target.exists() and relative not in previous:
                raise RuntimeError(f"Unmanaged overlay file: {target}")
            files[relative] = file

    destination.mkdir(parents=True, exist_ok=True)
    hashes = dict(previous)
    for relative, file in files.items():
        target = destination / relative
        target.parent.mkdir(parents=True, exist_ok=True)
        # Changed inputs must be newer than generated outputs for Ninja, even
        # when the source was edited before an earlier build generated them.
        # Leave identical files untouched to avoid unnecessary rebuilds.
        if not target.exists() or digest(file) != digest(target):
            shutil.copyfile(file, target)
        hashes[relative] = digest(target)
    marker.write_text(json.dumps({"files": hashes}, indent=2) + "\n", encoding="utf-8")
    print(f"Staged {len(files)} files in {destination}", flush=True)


if __name__ == "__main__":
    for overlay in ("browser", "agent", "providers", "mcp-bridge"):
        sync(overlay)
