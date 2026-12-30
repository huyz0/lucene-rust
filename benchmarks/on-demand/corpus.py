"""Deterministic text projections for local Lucene search. No OpenSearch node."""
import bz2
import hashlib
import io
import json
import math
from pathlib import Path
import random
import re
import tempfile
import urllib.request
import xml.etree.ElementTree as ET

OSB = "https://dbyiw3u3rf9yr.cloudfront.net/corpora/"
SOURCES = {
    "big5": OSB + "big5/documents-100.json.zst",
    "http_logs": OSB + "http_logs/documents-181998.json.zst",
    "nyc_taxis": OSB + "nyc_taxis/documents.json.zst",
    "pmc": OSB + "pmc/documents.json.bz2",
    "so": OSB + "so/posts.json.bz2",
    "nested": OSB + "nested/documents.json.bz2",
    "geonames": OSB + "geonames/documents-2.json.bz2",
    "eventdata": OSB + "eventdata/eventdata.json.bz2",
    "noaa": OSB + "noaa/documents.json.bz2",
    "wiki": "https://dumps.wikimedia.org/enwiki/latest/enwiki-latest-pages-articles-multistream1.xml-p1p41242.bz2",
    "wikipedia": "https://huggingface.co/datasets/wikimedia/wikipedia/resolve/"
                 "b04c8d1ceb2f5cd4588862100d08de323dccfbaa/20231101.en/train-00000-of-00041.parquet",
    "synthetic": "seed:959",
}
# Downloads checked before use; the other sources stream and are checked by
# the projected corpus' own digest.
PINNED = {"wikipedia": "382e7f6f09e488b24793a7f7cfc659879d5a22da2cf2efec6491665f0c019677"}


def fetch_pinned(cache, name):
    """The pinned download for `name` in `cache`, fetched once and verified."""
    dest = cache / f"{name}-{PINNED[name][:12]}.src"
    if not dest.exists():
        cache.mkdir(parents=True, exist_ok=True)
        digest = hashlib.sha256()
        with tempfile.NamedTemporaryFile(dir=cache, delete=False) as tmp:
            request = urllib.request.Request(SOURCES[name], headers={"User-Agent": "lucene-rust-bench/1.0 (https://github.com/zeroio/lucene-rust)"})
            with urllib.request.urlopen(request, timeout=120) as raw:
                while chunk := raw.read(1 << 20):
                    digest.update(chunk)
                    tmp.write(chunk)
        if digest.hexdigest() != PINNED[name]:
            Path(tmp.name).unlink()
            raise ValueError(f"{name}: SHA-256 {digest.hexdigest()} is not the pinned {PINNED[name]}")
        Path(tmp.name).rename(dest)
    return dest


def project(name, doc):
    if name == "big5":
        return doc["message"]
    if name == "http_logs":
        return doc["request"]
    if name == "pmc":
        # Long articles: keep the first 1,500 words so 100k rows stay a few GB.
        return " ".join(doc.get("body", "").split()[:1500])
    if name == "so":
        return doc.get("title", "") + " " + doc.get("body", "")
    if name == "nested":
        return doc.get("title", "") + " " + " ".join(doc.get("tag", []))
    if name == "geonames":
        return doc.get("name", "") + " " + doc.get("alternatenames", "").replace(",", " ")
    if name == "eventdata":
        return doc.get("message", "")
    if name == "noaa":
        st = doc.get("station", {})
        terms = ["st" + st.get("id", ""), "state" + st.get("state_code", "").lower(),
                 "cc" + st.get("country_code", "").lower(), "m" + doc.get("date", "")[:7].replace("-", "")]
        terms += [k.lower() for k in ("TMIN", "TMAX", "PRCP", "SNWD", "SNOW", "TAVG", "WESD", "TOBS") if k in doc]
        return " ".join(terms)
    # Discrete categories and ~1 km grid cells, never raw numeric ranges.
    terms = [key + str(doc[key]) for key in ("vendor_id", "payment_type", "passenger_count", "rate_code_id")
             if key in doc]
    for key in ("pickup_location", "dropoff_location"):
        if doc.get(key):
            x, y = doc[key]
            terms.append(f"{key[:3]}x{math.floor(100*x)+18000}y{math.floor(100*y)+9000}")
    return " ".join(terms)


def documents(name, cache=None):
    if name == "wikipedia":
        # Whole articles (4.5 KB on average), the long-document case.
        import pyarrow.parquet as pq
        source = pq.ParquetFile(fetch_pinned(cache, name))
        for batch in source.iter_batches(columns=["text"], batch_size=2048):
            yield from batch.column(0).to_pylist()
        return
    if name == "synthetic":
        rng = random.Random(959)
        while True:
            yield " ".join("t" + str(rng.randrange(5000)) for _ in range(80))
    request = urllib.request.Request(SOURCES[name], headers={"User-Agent": "lucene-rust-bench/1.0 (https://github.com/zeroio/lucene-rust)"})
    with urllib.request.urlopen(request, timeout=120) as raw:
        if name == "wiki":
            with bz2.BZ2File(raw) as stream:
                for _, page in ET.iterparse(stream):
                    if not page.tag.endswith("}page"):
                        continue
                    if page.findtext("{*}ns") == "0" and page.find("{*}redirect") is None:
                        text = page.findtext("{*}revision/{*}text") or ""
                        words = re.findall(r"[A-Za-z]{2,}", text)
                        for offset in range(0, min(len(words) - 119, 2400), 120):
                            yield " ".join(words[offset:offset + 120])
                    page.clear()
            return
        if SOURCES[name].endswith(".bz2"):
            opened = bz2.BZ2File(raw)
        else:
            import zstandard
            opened = zstandard.ZstdDecompressor().stream_reader(raw)
        with io.BufferedReader(opened) as stream:
            for line in stream:
                yield project(name, json.loads(line))


def prepare(cache, name, count):
    version = hashlib.sha256(Path(__file__).read_bytes()).hexdigest()[:12]
    dest = cache / f"{name}-{count}-{version}"
    if not dest.exists():
        cache.mkdir(parents=True, exist_ok=True)
        with tempfile.TemporaryDirectory(dir=cache) as tmp:
            path = Path(tmp)
            digest = hashlib.sha256()
            with (path / "body").open("wb") as f:
                rows = 0
                for text in documents(name, cache):
                    line = (" ".join(text.split()) + "\n").encode()
                    if line == b"\n":
                        continue
                    digest.update(line)
                    f.write(line)
                    rows += 1
                    if rows == count:
                        break
                if rows != count:
                    raise ValueError(f"{name} supplied only {rows} of {count} records")
            (path / "sha256").write_text(digest.hexdigest())
            path.rename(dest)
    sha = (dest / "sha256").read_text()
    with (dest / "body").open("rb") as f:
        if hashlib.file_digest(f, "sha256").hexdigest() != sha:
            raise ValueError(f"Damaged corpus: {dest}")
    return dest / "body", sha
