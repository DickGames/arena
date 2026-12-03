#!/bin/sh
set -eu
engine=$(cd "$1" && pwd)
cd "$(dirname "$0")/.."
tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT
ARENA_REPLAY="$tmp/replay" cargo test --locked --manifest-path examples/tutorial-map/Cargo.toml engine_replay
cargo run --locked --manifest-path "$engine/Cargo.toml" -p engine-core --example arena_replay < "$tmp/replay"
