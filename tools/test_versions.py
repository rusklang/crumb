"""Exercise the first release and archived docs without touching real tags."""
import json
from pathlib import Path
import shutil
import subprocess
import sys
import tempfile
import unittest

from build_versioned_docs import ROOT, versions


class Versions(unittest.TestCase):
    def test_sort(self):
        self.assertEqual(versions([]), ([], "dev"))
        self.assertEqual(versions(["v1.0.0-rc.1", "junk"])[1], "dev")
        self.assertEqual(versions(["v1.0.0-rc.1", "v0.9.2", "v0.10.0"])[1], "v0.10.0")

    def test_release(self):
        with tempfile.TemporaryDirectory() as tmp:
            repo = Path(tmp)
            for name in ["tools", "docs", "examples"]:
                shutil.copytree(ROOT / name, repo / name, ignore=shutil.ignore_patterns("__pycache__"))
            for name in ["README.md", "Cargo.toml", "mkdocs.yml"]:
                shutil.copyfile(ROOT / name, repo / name)

            def git(*args):
                subprocess.run(["git", "-c", "user.name=Test", "-c", "user.email=test@example.org",
                                "-c", "commit.gpgsign=false", "-c", "tag.gpgsign=false", *args],
                               cwd=repo, check=True)

            git("init", "--quiet")
            source = repo / "docs/start.md"
            original = source.read_text()
            for tag in ["v0.1.0", "v0.2.0"]:
                source.write_text(original + f"\n\nSnapshot {tag}\n")
                git("add", ".")
                git("commit", "--quiet", "-m", tag)
                git("tag", tag)
            source.write_text(original + "\n\nSnapshot dev\n")
            subprocess.run([sys.executable, "tools/build_versioned_docs.py"], cwd=repo, check=True)
            site = repo / "target/docs-site"
            data = json.loads((site / "versions.json").read_text())
            self.assertEqual([item["version"] for item in data], ["v0.2.0", "v0.1.0", "dev"])
            self.assertEqual([item["version"] for item in data if "latest" in item["aliases"]],
                             ["v0.2.0"])
            for item in data:
                version = item["version"]
                self.assertIn(f"Snapshot {version}", (site / version / "start/index.html").read_text())
                if version != "dev":
                    self.assertIn(f'class="version">{version}<', (site / version / "index.html").read_text())
            for prefix in ["", "latest"]:
                self.assertIn("v0.2.0/start/", (site / prefix / "start/index.html").read_text())


if __name__ == "__main__":
    unittest.main()
