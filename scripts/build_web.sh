#!/usr/bin/env bash
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
OUT_DIR="${1:-$ROOT/dist}"

export PATH="$HOME/.cargo/bin:$PATH"

echo "[1/4] Building native binary (for web asset bundle export)..."
cargo build --release --offline --manifest-path "$ROOT/Cargo.toml"

echo "[2/4] Building WebAssembly release (wasm32-unknown-unknown)..."
cargo build --release --offline --target wasm32-unknown-unknown --manifest-path "$ROOT/Cargo.toml"

echo "[3/4] Generating wasm-bindgen JS/WASM bundle..."
rm -rf "$OUT_DIR"
mkdir -p "$OUT_DIR/pkg"
wasm-bindgen \
  --target web \
  --no-typescript \
  --out-dir "$OUT_DIR/pkg" \
  "$ROOT/target/wasm32-unknown-unknown/release/isaac-save-viewer.wasm"

cp "$ROOT/web/index.html" "$OUT_DIR/index.html"
cp "$ROOT/ui/icon.svg" "$OUT_DIR/icon.svg"
cp "$ROOT/assets/custom_logo.png" "$OUT_DIR/custom_logo.png"
touch "$OUT_DIR/.nojekyll"

echo "[4/4] Exporting official game_assets + metadata.json + manifest.json into $OUT_DIR..."
"$ROOT/target/release/isaac-save-viewer" --export-web-bundle "$OUT_DIR"

echo "Done! Web bundle ready at: $OUT_DIR"
du -sh "$OUT_DIR" "$OUT_DIR/pkg" "$OUT_DIR/game_assets"
