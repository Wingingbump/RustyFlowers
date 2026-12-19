# Builds the Rust bouquet generator to WebAssembly and copies it next to the web page.
$ErrorActionPreference = 'Stop'
Set-Location $PSScriptRoot
rustup target add wasm32-unknown-unknown | Out-Null
cargo build --release --target wasm32-unknown-unknown
Copy-Item target/wasm32-unknown-unknown/release/rusty_flowers.wasm web/rusty_flowers.wasm -Force
$kb = [math]::Round((Get-Item web/rusty_flowers.wasm).Length / 1KB, 1)
Write-Host "Built web/rusty_flowers.wasm ($kb KB). Serve the web/ folder to view it."
