#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")"
if [[ ${1:-} == --build ]]; then
    ./foundry prepare
    exec cargo build --locked --manifest-path viewer/Cargo.toml
fi
exec ./foundry "$@"
