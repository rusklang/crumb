"""Assemble Crumb Pages from the working tree and this repository's release tags."""
from html import escape
import json
import os
from pathlib import Path
import re
import shutil
import subprocess
import tempfile

from mkdocs.commands.build import build
from mkdocs.config import load_config

from check_docs import check_site

ROOT = Path(__file__).resolve().parents[1]
SITE = ROOT / "target/docs-site"
RELEASE = re.compile(r"v(?:0|[1-9]\d*)\.(?:0|[1-9]\d*)\.(?:0|[1-9]\d*)(?:-[A-Za-z0-9]+(?:[.-][A-Za-z0-9]+)*)?")


def versions(tags):
    ordered = sorted(
        (tag for tag in tags if RELEASE.fullmatch(tag)),
        key=lambda tag: (tuple(map(int, tag[1:].split("-")[0].split("."))), "-" not in tag, tag),
        reverse=True,
    )
    default = next((tag for tag in ordered if "-" not in tag), "dev")
    return ordered, default


def build_one(source, version, output):
    config = load_config(str(source / "mkdocs.yml"), strict=True, site_dir=str(output / version))
    config.site_url = f"{config.site_url.rstrip('/')}/{version}/"
    config.extra["version"] = {"provider": "mike"}
    config.extra["crumb_version"] = version
    print(f"Building {version}", flush=True)
    config.plugins.on_startup(command="build", dirty=False)
    try:
        build(config)
    finally:
        config.plugins.on_shutdown()
    check_site(output / version, source)
    html = (output / version / "index.html").read_text(encoding="utf-8")
    if not re.search(r'"provider":\s*"mike"', html) or "{{version}}" in html:
        raise ValueError(f"Missing version information for {version}")


def redirect(page, destination):
    target = os.path.relpath(destination.parent, page.parent) + "/"
    page.parent.mkdir(parents=True, exist_ok=True)
    page.write_text(
        '<!doctype html><html lang="ja"><meta charset="utf-8"><title>Crumb</title>\n'
        f'<script>location.replace({json.dumps(target)} + location.search + location.hash)</script>\n'
        f'<meta http-equiv="refresh" content="0;url={escape(target, quote=True)}">\n'
        f'<a href="{escape(target, quote=True)}">Crumb を開く</a></html>\n',
        encoding="utf-8",
    )


def assemble(output, tags, default):
    manifest = [
        {"version": v, "title": "dev（開発版）" if v == "dev" else v,
         "aliases": ["latest"] if v == default else []}
        for v in [*tags, "dev"]
    ]
    (output / "versions.json").write_text(json.dumps(manifest, ensure_ascii=False) + "\n")
    routes = {}
    for v in [default, "dev", *tags]:
        for page in (output / v).rglob("index.html"):
            path = page.relative_to(output / v)
            if path.parts[0] in {"latest", "dev", *tags}:
                raise ValueError(f"Reserved version path: {path}")
            routes.setdefault(path, page)
    for path, page in routes.items():
        redirect(output / path, page)
        redirect(output / "latest" / path, page)
    shutil.copyfile(output / default / "404.html", output / "404.html")


def main():
    tags, default = versions(subprocess.check_output(
        ["git", "tag", "--list", "v*"], cwd=ROOT, text=True
    ).splitlines())
    SITE.parent.mkdir(exist_ok=True)
    with tempfile.TemporaryDirectory(dir=SITE.parent) as staging, tempfile.TemporaryDirectory() as tmp:
        output = Path(staging)
        build_one(ROOT, "dev", output)
        if tags:
            # Keep the caller's checkout and local edits intact. Only build trusted release tags.
            history = Path(tmp) / "history"
            subprocess.run(["git", "clone", "--quiet", "--no-checkout", ROOT, history], check=True)
            for tag in tags:
                checkout = Path(tmp) / tag
                subprocess.run(["git", "worktree", "add", "--quiet", "--detach",
                                checkout, f"refs/tags/{tag}"], cwd=history, check=True)
                build_one(checkout, tag, output)
        assemble(output, tags, default)
        if SITE.exists():
            shutil.rmtree(SITE)
        output.rename(SITE)
    print(f"Latest: {default} | {SITE}")


if __name__ == "__main__":
    main()
