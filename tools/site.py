#!/usr/bin/env python3
"""Build the three public Concord pages from the reviewed local sources.

The published artifact includes only the HTML documents. Relative links to
source files and Markdown pages become GitHub links pinned to the same commit.
No network calls, third-party site generator, or unpublished source upload.
"""

import argparse
from html import escape, unescape
from html.parser import HTMLParser
from pathlib import Path
import re
import subprocess
from urllib.parse import quote, unquote, urlsplit

ROOT = Path(__file__).resolve().parents[1]
PAGES = {"index.html": "index.html", "design.html": "design.html", "guide.html": "guide.html"}
HREF = re.compile(r'(?P<prefix>\bhref\s*=\s*)(?P<quote>["\'])(?P<value>.*?)(?P=quote)', re.I)
GITHUB = "https://github.com/gqsnt/concord_api"


class Links(HTMLParser):
    def __init__(self):
        super().__init__(convert_charrefs=True)
        self.href = []
        self.ids = set()

    def handle_starttag(self, _tag, attributes):
        for name, value in attributes:
            if name == "href" and value is not None:
                self.href.append(value)
            elif name == "id" and value is not None:
                if value in self.ids:
                    raise ValueError(f"duplicate HTML id {value!r}")
                self.ids.add(value)


def links(content):
    document = Links()
    document.feed(content)
    document.close()
    return document


def revision(root, supplied):
    commit = supplied or subprocess.check_output(
        ["git", "rev-parse", "HEAD"], cwd=root, text=True
    ).strip()
    if not re.fullmatch(r"[0-9a-f]{40}", commit):
        raise ValueError("revision must be a complete Git commit SHA")
    return commit


def rewrite(root, source, content, commit):
    def replace(match):
        href = unescape(match.group("value"))
        url = urlsplit(href)
        # External URLs and same-document anchors are already usable as written.
        if url.scheme or url.netloc or not url.path:
            return match.group(0)
        target = (source.parent / unquote(url.path)).resolve()
        relative = target.relative_to(root)
        if not target.is_file():
            raise ValueError(f"{source.name}: missing link target {href!r}")
        if relative.parent == Path("docs") and relative.name in PAGES:
            destination = relative.name
        else:
            # Pin source evidence to the exact version that generated this site.
            subprocess.run(["git", "ls-files", "--error-unmatch", "--", str(relative)],
                           cwd=root, check=True, stdout=subprocess.DEVNULL)
            destination = f"{GITHUB}/blob/{commit}/{quote(relative.as_posix(), safe='/')}"
        if url.query:
            destination += "?" + url.query
        if url.fragment:
            destination += "#" + url.fragment
        delim = match.group("quote")
        return match.group("prefix") + delim + escape(destination, quote=True) + delim

    return HREF.sub(replace, content)


def verify(outputs):
    pages = {name: links(content) for name, content in outputs.items()}
    for name, page in pages.items():
        for href in page.href:
            url = urlsplit(href)
            if url.scheme or url.netloc:
                continue
            target = unquote(url.path) or name
            if target not in pages:
                raise ValueError(f"{name}: invalid published link {href!r}")
            if url.fragment and unquote(url.fragment) not in pages[target].ids:
                raise ValueError(f"{name}: invalid published anchor {href!r}")
    return sum(len(page.href) for page in pages.values())


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--output", type=Path, default=ROOT / "target/pages")
    parser.add_argument("--revision", help="complete commit SHA (defaults to HEAD)")
    args = parser.parse_args()
    root = ROOT.resolve()
    commit = revision(root, args.revision)
    outputs = {}
    for name, filename in PAGES.items():
        source = root / "docs" / filename
        content = source.read_text(encoding="utf-8")
        if name != "index.html":
            # The authored documents use their brand as a page-top link. In the
            # published site the same link returns to the documentation home.
            brand = '<a class="brand" href="#top"'
            if content.count(brand) != 1:
                raise ValueError(f"{name}: expected one Concord brand link")
            content = content.replace(brand, '<a class="brand" href="index.html"', 1)
            if name == "guide.html":
                content = content.replace('aria-label="Concord guide"', 'aria-label="Concord documentation home"', 1)
        outputs[name] = rewrite(root, source, content, commit)
    count = verify(outputs)
    output = args.output.resolve()
    output.mkdir(parents=True, exist_ok=True)
    expected = {*outputs, ".nojekyll"}
    unexpected = [item.name for item in output.iterdir()
                  if item.name not in expected or not item.is_file() or item.is_symlink()]
    if unexpected:
        raise ValueError(f"refusing to overlay unexpected files in {output}: {unexpected}")
    for name, content in outputs.items():
        (output / name).write_text(content, encoding="utf-8")
    (output / ".nojekyll").touch()
    print(f"PAGES: {len(outputs)} pages; {count} hrefs checked; source revision {commit}")


if __name__ == "__main__":
    main()
