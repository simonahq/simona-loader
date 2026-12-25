#!/usr/bin/env bash
set -euo pipefail

ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
OUT_DIR="$ROOT_DIR/build"
mkdir -p "$OUT_DIR"

cd "$ROOT_DIR"

echo "[1/2] Building Linux client (release)..."
cargo build --release --locked --manifest-path client/Cargo.toml
cp -f client/target/release/loader "$OUT_DIR/loader-linux"
chmod 0755 "$OUT_DIR/loader-linux"

echo "[2/2] Building Windows client (x86_64-pc-windows-msvc, release)..."
cargo xwin build --release --locked --target x86_64-pc-windows-msvc --manifest-path client/Cargo.toml
cp -f client/target/x86_64-pc-windows-msvc/release/loader.exe "$OUT_DIR/loader.exe"

echo
echo "Built binaries in $OUT_DIR:"
ls -lh "$OUT_DIR/loader-linux" "$OUT_DIR/loader.exe"
sha256sum "$OUT_DIR/loader-linux" "$OUT_DIR/loader.exe"
