"""Run the size-mapping transitions with the optional mapper installed on a dedicated node."""
import hashlib
from pathlib import Path
import tempfile
import urllib.request

import nodectl
import verify_engine


def main():
    import argparse
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("name")
    parser.add_argument("port", type=int)
    args = parser.parse_args()
    # Pin the plugin independently of the distribution, which does not bundle it.
    url = "https://artifacts.opensearch.org/releases/plugins/mapper-size/3.9.0/mapper-size-3.9.0.zip"
    sha256 = "2e03ecfdccb815620ef821b021e94757844012a19fc6c1f4b67d6d075e5cbe83"
    with tempfile.TemporaryDirectory() as tmp:
        archive = Path(tmp) / "mapper-size.zip"
        with urllib.request.urlopen(url, timeout=60) as response:
            data = response.read()
        if hashlib.sha256(data).hexdigest() != sha256:
            raise RuntimeError("mapper-size archive did not match the pinned SHA-256")
        archive.write_bytes(data)
        try:
            verify_engine.BASE = nodectl.run(
                args.name, "plugin-size", args.port, keep=["opensearch-custom-codecs"],
                zips=[nodectl.latest_zip(), str(archive)], store_key=True,
            )
            verify_engine.mapper_size(require_installed=True)
            if verify_engine.FAILURES:
                raise AssertionError(verify_engine.FAILURES)
            print(f"mapper-size: {verify_engine.CHECKS[0]} checks passed")
        finally:
            nodectl.rm(args.name)


if __name__ == "__main__":
    main()
