#!/bin/sh
set -eu
HERE=$(CDPATH= cd -- "$(dirname -- "$0")/../.." && pwd)
BIN="$HERE/target/release/codecity"

if [ ! -x "$BIN" ]; then
    echo "release binary missing: $BIN (run scripts/linux/build.sh first)" >&2
    exit 1
fi

exec "$BIN" "$@"
