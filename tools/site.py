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
        markdown = markdown.replace("{{version}}", package if version == "dev" else version.removeprefix("v"))
    if page.file.src_uri == "examples.md":
        def include(match):
            name = match[1]
            code = (ROOT / "examples" / name).read_text(encoding="utf-8")
            return f"```text\n{code.rstrip()}\n```\n\n[{name} を開く](sources/{name})"
        markdown = re.sub(r"^<!-- example: (\w+\.crumb) -->$", include, markdown, flags=re.M)
    if page.file.src_uri == "instructions.md":
        search = """
<form id="instruction-filter" role="search" aria-label="命令検索" hidden>
  <label for="op-query">命令を検索</label>
  <div>
    <input type="search" id="op-query" name="op" placeholder="名前・型・説明で検索"
           autocomplete="off" aria-describedby="op-status">
    <button type="reset">クリア</button>
  </div>
  <output id="op-status" for="op-query" role="status" aria-live="polite"></output>
</form>
"""
        title, body = markdown.split("\n", 1)
        markdown = title + "\n" + search + body
    return markdown
