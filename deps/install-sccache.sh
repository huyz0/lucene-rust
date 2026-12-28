#!/usr/bin/env bash
# Install the same verified, static binary on Linux and in the test image.
set -euo pipefail
dest="${1:-${CARGO_HOME:-$HOME/.cargo}/bin}"
version=v0.23.0
arch=$(uname -m)
case "$(uname -s)-$arch" in
  Linux-x86_64) sha=14a7dbbc66390341a5107c442d01e2c79b384d9730eaa5e480c7fbb75133fecb ;;
  Linux-aarch64) sha=1fbb6f1e11cd2ffff123b448c45d4b436f79f308a7134a9f1bfb3f1138109007 ;;
  *) echo 'Install sccache with your platform package manager.' >&2; exit 1 ;;
esac
tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT
name=sccache-$version-$arch-unknown-linux-musl
curl -fsSL --retry 3 "https://github.com/mozilla/sccache/releases/download/$version/$name.tar.gz" -o "$tmp/archive"
echo "$sha  $tmp/archive" | sha256sum -c -
tar -C "$tmp" -xzf "$tmp/archive" "$name/sccache"
install -D -m 755 "$tmp/$name/sccache" "$dest/sccache"
