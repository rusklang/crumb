"""Check the site and compile the examples from the introductory guides."""
import json
from pathlib import Path
import re
import subprocess
import tempfile
from html.parser import HTMLParser
from urllib.parse import unquote, urljoin, urlsplit

ROOT = Path(__file__).resolve().parents[1]
SITE = ROOT / "target/site"


class Links(HTMLParser):
    def __init__(self):
        super().__init__()
        self.targets = set()
        self.links = []

    def handle_starttag(self, tag, attrs):
        values = dict(attrs)
        if "id" in values:
            self.targets.add(values["id"])
        for key in ["href", "src"]:
            if values.get(key):
                self.links.append(values[key])


def check_site(site=SITE, source=ROOT):
    pages = {}
    for path in site.rglob("index.html"):
        page = Links()
        page.feed(path.read_text(encoding="utf-8"))
        pages[path.relative_to(site).as_posix()] = page
    for path, page in pages.items():
        for link in page.links:
            url = urlsplit(urljoin("/" + path, link))
            if url.scheme or url.netloc:
                continue
            target = unquote(url.path).lstrip("/")
            if target.endswith("/") or not target:
                target += "index.html"
            if not (site / target).is_file():
                raise ValueError(f"{path}: missing {link}")
            if url.fragment and target in pages and unquote(url.fragment) not in pages[target].targets:
                raise ValueError(f"{path}: missing anchor {link}")

    index = json.loads((site / "search/search_index.json").read_text())
    indexed = {item["location"].split("#")[0] + "index.html" for item in index["docs"]}
    if pages.keys() - indexed:
        raise ValueError(f"Pages missing from search: {pages.keys() - indexed}")
    sample_page = (site / "examples/index.html").read_text(encoding="utf-8")
    for path in (source / "examples").glob("*.crumb"):
        if f"sources/{path.name}" not in sample_page:
            raise ValueError(f"Missing example in guide: {path}")
        if path.read_bytes() != (site / "sources" / path.name).read_bytes():
            raise ValueError(f"Stale example: {path}")
    print(f"Checked {len(pages)} pages, internal links and search index")


def examples(page, language):
    text = (ROOT / "docs" / page).read_text(encoding="utf-8")
    return re.findall(rf"^```{language}\n(.*?)^```", text, re.M | re.S)


def check_guides(tmp):
    subprocess.run(["cargo", "build", "--offline", "--locked", "--target-dir", "target"], cwd=ROOT, check=True)
    cli = ROOT / "target/debug/crumb"
    program = examples("start.md", "text")[0]
    if program != examples("index.md", "text")[0]:
        raise ValueError("Homepage and first tutorial disagree")
    result = subprocess.run([cli], input=program, text=True, capture_output=True, check=True)
    if "define i32 @main()" not in result.stdout:
        raise ValueError("Tutorial did not generate @main")
    (tmp / "main.crumb").write_text(program.replace("ret %answer", "ret %missing"))
    result = subprocess.run([cli, "main.crumb"], cwd=tmp, text=True, capture_output=True)
    if result.returncode == 0 or result.stderr != examples("start.md", "text")[-1]:
        raise ValueError(f"Diagnostic differs from tutorial: {result.stderr}")

    guide = examples("rust.md", "rust")
    if len(guide) != 3:
        raise ValueError("Expected three Rust snippets")
    deps = examples("rust.md", "toml")[0].replace('"../crumb"', json.dumps(str(ROOT)))
    (tmp / "Cargo.toml").write_text(
        '[package]\nname="guide"\nversion="0.1.0"\nedition="2024"\n' + deps
    )
    (tmp / "src/bin").mkdir(parents=True)
    for n, snippet in enumerate(guide):
        name = f"guide{n}"
        (tmp / f"src/bin/{name}.rs").write_text(snippet, encoding="utf-8")
        subprocess.run(["cargo", "run", "--offline", "--quiet", "--bin", name],
                       cwd=tmp, capture_output=True, check=True)
    print("Checked Crumb and Rust guides")


if __name__ == "__main__":
    check_site()
    with tempfile.TemporaryDirectory() as directory:
        check_guides(Path(directory))
