#!/usr/bin/env sh
# Builds the Rust bouquet generator to WebAssembly and copies it next to the web page.
set -e
cd "$(dirname "$0")"
rustup target add wasm32-unknown-unknown >/dev/null
cargo build --release --target wasm32-unknown-unknown
cp target/wasm32-unknown-unknown/release/rusty_flowers.wasm web/rusty_flowers.wasm
echo "Built web/rusty_flowers.wasm. Serve the web/ folder to view it."
