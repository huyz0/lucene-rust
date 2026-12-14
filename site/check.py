"""Check the generated documentation and the request examples in the new guides."""

import json
import re
from html.parser import HTMLParser
from pathlib import Path
from urllib.parse import unquote, urlsplit

SITE = Path(__file__).resolve().parent
BOOK = SITE / "book"
SRC = SITE / "src"


class Links(HTMLParser):
    def __init__(self):
        super().__init__()
        self.ids = set()
        self.urls = []

    def handle_starttag(self, tag, attrs):
        fields = dict(attrs)
        if "id" in fields:
            self.ids.add(fields["id"])
        if tag in ("a", "img"):
            url = fields.get("href" if tag == "a" else "src")
            if url:
                self.urls.append(url)


def examples(path):
    """One REST request per block, including bulk requests with NDJSON."""
    for language, block in re.findall(r"^```(http|json)\n(.*?)^```", path.read_text(encoding="utf-8"), re.M | re.S):
        body = block.strip()
        if language == "http":
            request, _, body = body.partition("\n")
            if not re.fullmatch(r"(GET|PUT|POST|DELETE|HEAD|PATCH) /\S+", request):
                raise ValueError(f"invalid request line {request}")
            if "/_bulk" in request:
                for line in body.splitlines():
                    json.loads(line)
                continue
            if not body and request.startswith(("GET ", "HEAD ", "DELETE ")):
                continue
        json.loads(body)


def main():
    errors = []
    pages = {}
    for path in BOOK.rglob("*.html"):
        if path.name in ("print.html", "404.html"):
            continue
        page = Links()
        page.feed(path.read_text(encoding="utf-8"))
        pages[path] = page

    summary = (SRC / "SUMMARY.md").read_text(encoding="utf-8")
    chapters = re.findall(r"\]\(([^)]+\.md)\)", summary)
    if not chapters:
        errors.append("No chapters in SUMMARY.md")
    if len(set(chapters)) != len(chapters):
        errors.append("Duplicate chapter in SUMMARY.md")
    for chapter in chapters:
        target = BOOK if chapter == "introduction.md" else BOOK / chapter[:-3]
        if target / "index.html" not in pages or (BOOK / chapter).with_suffix(".html") not in pages:
            errors.append(f"Missing chapter {chapter}")
    for path, page in pages.items():
        for url in page.urls:
            parsed = urlsplit(url)
            if parsed.scheme or parsed.netloc:
                continue
            name = unquote(parsed.path)
            if name.startswith("/lucene-rust/"):
                dest = BOOK / name[len("/lucene-rust/"):]
            else:
                dest = path.parent / name if name else path
            dest = dest.resolve()
            if dest.is_dir():
                dest = dest / "index.html"
            if (not dest.is_relative_to(BOOK) or not dest.is_file()
                    or (parsed.fragment and dest in pages and unquote(parsed.fragment) not in pages[dest].ids)):
                errors.append(f"{path.relative_to(BOOK)}: unresolved {url}")

    for folder in ("learn", "vectors"):
        for path in (SRC / folder).glob("*.md"):
            if path.relative_to(SRC).as_posix() not in chapters:
                errors.append(f"Missing from sidebar: {path.name}")
            try:
                examples(path)
            except ValueError as error:
                errors.append(f"{path.name}: {error}")
    if errors:
        raise SystemExit("\n".join(errors))
    print(f"Checked {len(chapters)} chapters, {sum(len(p.urls) for p in pages.values())} links and guide examples")


if __name__ == "__main__":
    main()
