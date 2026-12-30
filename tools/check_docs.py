"""Check the language switch and local inline links in the project guides."""
from pathlib import Path
import re
from urllib.parse import unquote, urlsplit

ROOT = Path(__file__).resolve().parent.parent


def pages():
    yield from ROOT.glob("*.md")
    for section in ("docs", "demo", "geometry", "programs", "examples"):
        yield from (ROOT / section).rglob("*.md")


def headings(text):
    # The guides use plain, unique Markdown headings for section links.
    for title in re.findall(r"^#{1,6} +(.+)$", text, flags=re.M):
        yield re.sub(r"[^\w -]", "", title.lower()).strip().replace(" ", "-")


def check():
    guides = {p: p.read_text(encoding="utf-8") for p in pages()}
    failures = []
    links = 0
    for page, text in sorted(guides.items()):
        name = page.relative_to(ROOT)
        if page.name.endswith(".en.md"):
            peer = page.with_name(page.name[:-6] + ".md")
        else:
            peer = page.with_suffix(".en.md")
        if peer not in guides or f"]({peer.name})" not in text:
            failures.append(f"{name} needs a link to its counterpart {peer.name}")
        for url in re.findall(r"\]\(([^\s)]+)\)", text):
            ref = urlsplit(url)
            if ref.scheme or ref.netloc:
                continue
            links += 1
            path = (page.parent / unquote(ref.path)).resolve() if ref.path else page
            if not path.exists():
                failures.append(f"{name} links to missing path {url}")
            elif ref.fragment:
                if path.is_dir():
                    path = path / "README.md"
                if unquote(ref.fragment) not in headings(guides.get(path, "")):
                    failures.append(f"{name} links to missing section {url}")
    if failures:
        raise SystemExit("\n".join(failures))
    print(f"Verified {len(guides) // 2} bilingual document pairs and {links} local links.")


if __name__ == "__main__":
    check()
