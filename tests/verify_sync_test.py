import importlib.util
import os
from pathlib import Path
import subprocess
import tempfile
import unittest
from unittest.mock import patch

SPEC = importlib.util.spec_from_file_location(
    "verify_sync", Path(__file__).resolve().parents[1] / "scripts" / "verify-sync.py"
)
verify = importlib.util.module_from_spec(SPEC)
SPEC.loader.exec_module(verify)


def git(repo, *args):
    result = subprocess.run(
        ["git", "-C", str(repo), "-c", "user.name=Darkwolf Test",
         "-c", "user.email=test@example.invalid", *args],
        capture_output=True, text=True, env=verify.git_environment(),
    )
    if result.returncode:
        raise RuntimeError(result.stderr.strip())
    return result.stdout.strip()


class VerifySyncTest(unittest.TestCase):
    def setUp(self):
        self.temp = tempfile.TemporaryDirectory()
        self.addCleanup(self.temp.cleanup)
        self.checkout = Path(self.temp.name)
        self.root = self.checkout / "src"
        self.child = self.root / "vendor"
        self.root.mkdir()
        git(self.root, "init", "-q")
        (self.root / "readme").write_text("root", encoding="utf-8")
        git(self.root, "add", "readme")
        git(self.root, "commit", "-qm", "root")
        self.child.mkdir()
        git(self.child, "init", "-q")
        (self.child / "file").write_text("child", encoding="utf-8")
        git(self.child, "add", "file")
        git(self.child, "commit", "-qm", "child")
        self.child_rev = git(self.child, "rev-parse", "HEAD")
        git(self.root, "update-index", "--add", "--cacheinfo", f"160000,{self.child_rev},vendor")
        git(self.root, "commit", "-qm", "pin")
        self.root_rev = git(self.root, "rev-parse", "HEAD")
        self.pins = {"src": self.root_rev, "src/vendor": self.child_rev}

    def test_clean_and_independent_child(self):
        verify.verify_repo(self.checkout, "src", self.root_rev, self.pins)
        verify.verify_repo(self.checkout, "src/vendor", self.child_rev, self.pins)
        (self.child / "file").write_text("changed", encoding="utf-8")
        verify.verify_repo(self.checkout, "src", self.root_rev, self.pins)
        with self.assertRaisesRegex(RuntimeError, "Local changes"):
            verify.verify_repo(self.checkout, "src/vendor", self.child_rev, self.pins)

    def test_unlisted_worktree_is_rejected(self):
        with self.assertRaisesRegex(RuntimeError, "Unlisted gitlink"):
            verify.verify_repo(self.checkout, "src", self.root_rev, {"src": self.root_rev})

    def test_wrong_revision_and_staged_gitlink_are_rejected(self):
        with self.assertRaisesRegex(RuntimeError, "Expected"):
            verify.verify_repo(self.checkout, "src", "0" * 40, self.pins)
        git(self.root, "update-index", "--cacheinfo", f"160000,{'1' * 40},vendor")
        with self.assertRaisesRegex(RuntimeError, "Staged changes"):
            verify.verify_repo(self.checkout, "src", self.root_rev, self.pins)

    def test_uninitialized_gitlink_must_be_empty(self):
        git(self.root, "update-index", "--add", "--cacheinfo", f"160000,{self.child_rev},optional")
        git(self.root, "commit", "-qm", "optional")
        self.root_rev = git(self.root, "rev-parse", "HEAD")
        verify.verify_repo(self.checkout, "src", self.root_rev, self.pins)
        optional = self.root / "optional"
        optional.mkdir()
        (optional / "unexpected").write_text("data", encoding="utf-8")
        with self.assertRaisesRegex(RuntimeError, "Unlisted gitlink"):
            verify.verify_repo(self.checkout, "src", self.root_rev, self.pins)

    def test_git_environment_cannot_redirect_verification(self):
        with patch.dict(os.environ, {"GIT_DIR": str(self.child / ".git"), "GIT_INDEX_FILE": "missing-index"}):
            self.assertEqual(verify.verify_repo(self.checkout, "src", self.root_rev, self.pins), {"src/vendor"})

    def test_hidden_index_entries_are_rejected(self):
        git(self.root, "update-index", "--assume-unchanged", "readme")
        (self.root / "readme").write_text("changed", encoding="utf-8")
        with self.assertRaisesRegex(RuntimeError, "Hidden"):
            verify.verify_repo(self.checkout, "src", self.root_rev, self.pins)

    def test_external_filters_are_rejected(self):
        git(self.root, "config", "filter.test.clean", "echo unsafe")
        with self.assertRaisesRegex(RuntimeError, "Unsupported Git configuration"):
            verify.verify_repo(self.checkout, "src", self.root_rev, self.pins)


if __name__ == "__main__":
    unittest.main()
