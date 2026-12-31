"""Build a native GNU/Linux Crumb package and test the extracted files."""
import argparse
import hashlib
import json
import os
from pathlib import Path
import shutil
import subprocess
import tarfile
from tempfile import TemporaryDirectory
import tomllib

ROOT = Path(__file__).resolve().parents[1]
TARGET = "x86_64-unknown-linux-gnu"


def digest(path):
    with path.open("rb") as stream:
        return hashlib.file_digest(stream, "sha256").hexdigest()


def output(*args, cwd=ROOT, data=b""):
    return subprocess.check_output(args, cwd=cwd, input=data, timeout=60)


def check_package(archive, stage, work, version):
    installed = work / "installed"
    with tarfile.open(archive) as tar:
        tar.extractall(installed, filter="data")

    def files(root):
        return {p.relative_to(root): digest(p) for p in root.rglob("*") if p.is_file()}

    if files(stage) != files(installed):
        raise ValueError("extracted package differs from staging")

    project = work / "empty project"
    project.mkdir()
    binary = installed / "crumb"
    if output(binary, "--version", cwd=project) != f"crumb {version}\n".encode():
        raise ValueError("package version differs from Cargo.toml")
    sample = installed / "examples/write.crumb"
    ir = project / "program.ll"
    output(binary, sample, "-o", ir, cwd=project)
    if output(binary, "-", cwd=project, data=sample.read_bytes()) != ir.read_bytes():
        raise ValueError("file and pipe output differ")
    exe = project / "program"
    output(os.getenv("CLANG") or "clang", "-Xclang", "-llvm-verify-each",
           ir, "-lm", "-o", exe, cwd=project)
    if output(exe, cwd=project) != "日本\n".encode():
        raise ValueError("unexpected program output")


def build(destination, tag):
    package = tomllib.loads((ROOT / "Cargo.toml").read_text())["package"]
    version = package["version"]
    rust = output("rustc", "-vV").decode().strip()
    if f"host: {TARGET}" not in rust.splitlines():
        raise ValueError(f"requires a native {TARGET} toolchain")
    revision = output("git", "rev-parse", "HEAD").decode().strip()
    modified = bool(output("git", "status", "--porcelain", "--untracked-files=normal"))
    if tag is not None:
        if tag != f"v{version}" or modified:
            raise ValueError(f"release requires a clean checkout of v{version}")
        tagged = output("git", "rev-parse", f"refs/tags/{tag}^{{commit}}").decode().strip()
        if tagged != revision:
            raise ValueError("tag does not match the checkout")
    suffix = "-dev" if modified else ""
    name = f"crumb-{version}{suffix}-{TARGET}.tar.gz"
    destination.mkdir(parents=True, exist_ok=True)
    with TemporaryDirectory(dir=destination) as tmp:
        work = Path(tmp)
        stage = work / "package"
        stage.mkdir()
        build_dir = work / "build"
        subprocess.run(["cargo", "build", "--offline", "--locked", "--release", "--bin", "crumb",
                        "--target", TARGET, "--target-dir", build_dir], cwd=ROOT, check=True)
        binary = stage / "crumb"
        shutil.copy2(build_dir / TARGET / "release/crumb", binary)
        (stage / "examples").mkdir()
        for sample in (ROOT / "examples").glob("*.crumb"):
            shutil.copy2(sample, stage / "examples" / sample.name)
        for notice in ("LICENSE", "LICENSE-MIT-0"):
            if not (ROOT / notice).read_text(encoding="utf-8").strip():
                raise ValueError(f"empty license notice: {notice}")
            shutil.copy2(ROOT / notice, stage / notice)
        rust_docs = Path(output("rustc", "--print", "sysroot").decode().strip()) / "share/doc/rust"
        std = stage / "THIRD-PARTY-LICENSES/rust-standard-library"
        shutil.copytree(rust_docs / "licenses", std / "licenses")
        shutil.copy2(rust_docs / "COPYRIGHT-library.html", std)
        info = {"revision": revision, "modified": modified, "version": f"crumb {version}",
                "source_url": package["repository"], "sha256": digest(binary)}
        manifest = {"target": TARGET, "rustc": rust, "compilers": {"crumb": info}}
        (stage / "candidate.json").write_text(json.dumps(manifest, indent=2) + "\n")
        archive = work / name
        with tarfile.open(archive, "w:gz") as tar:
            for item in sorted(stage.iterdir()):
                tar.add(item, arcname=item.name)
        check_package(archive, stage, work, version)
        checksum = work / (name + ".sha256")
        checksum.write_text(f"{digest(archive)}  {name}\n")
        archive.replace(destination / name)
        checksum.replace(destination / checksum.name)
        print(destination / name)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--output", type=Path, default=ROOT / "target/candidates")
    parser.add_argument("--tag", help="require the given release tag and a clean tree")
    args = parser.parse_args()
    build(args.output.resolve(), args.tag)
