#!/bin/sh
set -eu
HERE=$(CDPATH= cd -- "$(dirname -- "$0")/../.." && pwd)

if [ -f "$HOME/.cargo/env" ]; then
    . "$HOME/.cargo/env"
fi

if ! command -v cargo >/dev/null 2>&1; then
    echo "Rust/cargo is required but missing" >&2
    exit 1
fi

VERSION=$(sed -n 's/^version = "\(.*\)"/\1/p' "$HERE/Cargo.toml" | head -1)
OS=$(uname -s | tr '[:upper:]' '[:lower:]')
ARCH=$(uname -m)
NAME="codecity-v${VERSION}-${OS}-${ARCH}"
DIST="$HERE/dist"
STAGE="$DIST/$NAME"

cargo build --release --manifest-path "$HERE/Cargo.toml"

rm -rf "$STAGE"
mkdir -p "$STAGE"
cp "$HERE/target/release/codecity" "$STAGE/"
cp "$HERE/README.md" "$HERE/LICENSE" "$STAGE/"
tar -C "$DIST" -czf "$DIST/$NAME.tar.gz" "$NAME"
rm -rf "$STAGE"

echo "Packaged $DIST/$NAME.tar.gz"
