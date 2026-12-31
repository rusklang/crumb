"""Build documentation from the same files used by the compiler tests."""
from pathlib import Path
import re
import tomllib

from mkdocs.structure.files import File

ROOT = Path(__file__).resolve().parents[1]


def on_files(files, config, **kwargs):
    readme = (ROOT / "README.md").read_text(encoding="utf-8")
    overview = readme[readme.index("## テスト"):].replace("](docs/", "](")
    files.append(File.generated(config, "compiler.md", content="# 処理系の概要\n\n" + overview))
    for path in sorted((ROOT / "examples").glob("*.crumb")):
        files.append(File.generated(config, "sources/" + path.name, abs_src_path=str(path)))
    return files


def on_page_markdown(markdown, page, config, **kwargs):
    version = config.extra.get("crumb_version", "dev")
    revision = "main" if version == "dev" else version
    markdown = markdown.replace("](../README.md#", "](compiler.md#")
    markdown = markdown.replace("](../examples/", "](sources/")
    markdown = re.sub(r"\]\((?:\.\./)?tests/", f"]({config.repo_url}/blob/{revision}/tests/", markdown)
    if page.file.src_uri == "index.md":
        package = tomllib.loads((ROOT / "Cargo.toml").read_text())["package"]["version"]
        markdown = markdown.replace("{{version}}", f"開発版　{package}" if version == "dev" else version)
    if page.file.src_uri == "examples.md":
        def include(match):
            name = match[1]
            code = (ROOT / "examples" / name).read_text(encoding="utf-8")
            return f"```text\n{code.rstrip()}\n```\n\n[{name} を開く](sources/{name})"
        markdown = re.sub(r"^<!-- example: (\w+\.crumb) -->$", include, markdown, flags=re.M)
    if page.file.src_uri == "instructions.md":
        search = """
<div id="instruction-filter" hidden>
  <label for="op-query">命令を絞り込む</label>
  <input type="search" id="op-query" placeholder="命令名や説明を入力（例：overflow、確保）" autocomplete="off">
  <output for="op-query" aria-live="polite"></output>
</div>
"""
        title, body = markdown.split("\n", 1)
        page.meta["hide"] = ["navigation"]
        markdown = title + "\n" + search + body
    return markdown
