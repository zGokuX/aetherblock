#!/bin/bash
# Builds Windows binaries and stages a release for the launcher in /mnt/user-data/outputs/release
set -e
cd "$(dirname "$0")/.."
VER=$(grep -m1 '^version' Cargo.toml | cut -d'"' -f2)
RUSTFLAGS="-C target-feature=+crt-static" cargo build --release --bins --target x86_64-pc-windows-gnu
OUT=/mnt/user-data/outputs/release
rm -rf "$OUT" && mkdir -p "$OUT"
cp target/x86_64-pc-windows-gnu/release/aetherblock.exe "$OUT/AetherBlock-$VER.exe"
cp target/x86_64-pc-windows-gnu/release/launcher.exe "$OUT/AetherBlock Launcher.exe"
SIZE=$(stat -c %s "$OUT/AetherBlock-$VER.exe")
LBUILD=$(sed -n 's/.*const LAUNCHER_BUILD: u32 = \([0-9]*\);.*/\1/p' src/bin/launcher.rs)
{ echo "version=$VER"; echo "file=AetherBlock-$VER.exe"; echo "size=$SIZE"; echo "launcher=$LBUILD"; echo "launcher_file=AetherBlock-Launcher-$LBUILD.exe"; echo "---"; cat CHANGELOG.txt; } > "$OUT/latest.txt"
# also keep a copy inside the repository for GitHub (raw download)
mkdir -p release
rm -f release/AetherBlock-*.exe
cp "$OUT/AetherBlock-$VER.exe" "$OUT/latest.txt" release/
cp "$OUT/AetherBlock Launcher.exe" release/
rm -f release/AetherBlock-Launcher-*.exe
cp "$OUT/AetherBlock Launcher.exe" "release/AetherBlock-Launcher-$LBUILD.exe"
ls -la "$OUT"
