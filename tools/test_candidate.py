"""Exercise release tags in an isolated repository."""
import hashlib
import json
from pathlib import Path
import shutil
import subprocess
import sys
import tarfile
from tempfile import TemporaryDirectory
import tomllib
import unittest

from candidate import ROOT, TARGET


class Candidate(unittest.TestCase):
    def test_release(self):
        with TemporaryDirectory() as tmp:
            repo = Path(tmp)
            (repo / "tools").mkdir()
            for name in ["src", "examples"]:
                shutil.copytree(ROOT / name, repo / name)
            for name in ["Cargo.toml", "Cargo.lock", "LICENSE", "LICENSE-MIT-0", ".gitignore", "tools/candidate.py"]:
                shutil.copy2(ROOT / name, repo / name)

            def git(*args):
                return subprocess.check_output(
                    ["git", "-c", "user.name=Test", "-c", "user.email=test@example.org",
                     "-c", "commit.gpgsign=false", "-c", "tag.gpgsign=false", *args],
                    cwd=repo, text=True).strip()

            def package(tag, failure=None):
                result = subprocess.run([sys.executable, "tools/candidate.py", "--tag", tag],
                                        cwd=repo, capture_output=True, text=True, timeout=120)
                if failure:
                    self.assertNotEqual(result.returncode, 0)
                    self.assertIn(failure, result.stderr)
                else:
                    self.assertEqual(result.returncode, 0, result.stderr)

            version = tomllib.loads((repo / "Cargo.toml").read_text())["package"]["version"]
            tag = f"v{version}"
            git("init", "--quiet")
            git("add", ".")
            git("commit", "--quiet", "-m", "candidate")
            git("tag", tag)
            package("v0.0.0-invalid", "requires a clean checkout")
            package(tag)
            archive = repo / "target/candidates" / f"crumb-{version}-{TARGET}.tar.gz"
            checksum = Path(str(archive) + ".sha256")
            self.assertEqual(checksum.read_text(),
                             f"{hashlib.sha256(archive.read_bytes()).hexdigest()}  {archive.name}\n")
            with tarfile.open(archive) as tar:
                for notice in ("LICENSE", "LICENSE-MIT-0"):
                    self.assertEqual(tar.extractfile(notice).read(), (ROOT / notice).read_bytes())
                info = json.load(tar.extractfile("candidate.json"))["compilers"]["crumb"]
                self.assertEqual(info["revision"], git("rev-parse", "HEAD"))
                self.assertFalse(info["modified"])
                self.assertEqual(info["sha256"], hashlib.sha256(tar.extractfile("crumb").read()).hexdigest())
            (repo / "change").touch()
            package(tag, "requires a clean checkout")
            git("add", "change")
            git("commit", "--quiet", "-m", "next")
            package(tag, "tag does not match")


if __name__ == "__main__":
    unittest.main()
