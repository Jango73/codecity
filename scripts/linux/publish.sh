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

cargo publish --manifest-path "$HERE/Cargo.toml" ${1+"$@"}
