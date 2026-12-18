#!/bin/bash
# Builds the Windows and Linux binaries and stages a release for the launchers in
# /mnt/user-data/outputs/release (and in the repository's release/ folder for GitHub).
# File names carry the system: ...-Windows.exe and ...-Linux.
set -e
cd "$(dirname "$0")/.."
VER=$(grep -m1 '^version' Cargo.toml | cut -d'"' -f2)
LBUILD=$(sed -n 's/.*const LAUNCHER_BUILD: u32 = \([0-9]*\);.*/\1/p' src/bin/launcher.rs)

# ---- Windows (static C runtime)
RUSTFLAGS="-C target-feature=+crt-static" cargo build --release --bins --target x86_64-pc-windows-gnu

# ---- Linux (glibc 2.28+, so it runs on most distributions from 2018 on). The ALSA sound
# library is linked against a stub that only names its functions; the real one is loaded at start.
mkdir -p target/linux-stubs
if [ ! -f target/linux-stubs/libasound.so ]; then
  python3 -m ziglang cc -target x86_64-linux-gnu.2.28 -shared -o target/linux-stubs/libasound.so -Wl,-soname,libasound.so.2 scripts/linux-stubs/asound_stub.c
fi
RUSTFLAGS="-L $(pwd)/target/linux-stubs" cargo zigbuild --release --bins --target x86_64-unknown-linux-gnu.2.28

OUT=/mnt/user-data/outputs/release
rm -rf "$OUT" && mkdir -p "$OUT"
WIN_GAME="AetherBlock-$VER-Windows.exe"
LIN_GAME="AetherBlock-$VER-Linux"
cp target/x86_64-pc-windows-gnu/release/aetherblock.exe "$OUT/$WIN_GAME"
cp target/x86_64-pc-windows-gnu/release/launcher.exe "$OUT/AetherBlock Launcher-Windows.exe"
cp target/x86_64-unknown-linux-gnu/release/aetherblock "$OUT/$LIN_GAME"
cp target/x86_64-unknown-linux-gnu/release/launcher "$OUT/AetherBlock Launcher-Linux"
chmod 755 "$OUT/$LIN_GAME" "$OUT/AetherBlock Launcher-Linux"
# a first download for Linux that keeps the "may run" permission
TMPD=$(mktemp -d)
cp "$OUT/AetherBlock Launcher-Linux" "$TMPD/" && chmod 755 "$TMPD/AetherBlock Launcher-Linux"
tar -C "$TMPD" --owner=0 --group=0 --mode=755 -czf "$OUT/AetherBlock Launcher-Linux.tar.gz" "AetherBlock Launcher-Linux"
rm -rf "$TMPD"
WSIZE=$(stat -c %s "$OUT/$WIN_GAME")
LSIZE=$(stat -c %s "$OUT/$LIN_GAME")
{
  echo "version=$VER"
  # the keys without a system are Windows (older launchers read these)
  echo "file=$WIN_GAME"; echo "size=$WSIZE"
  echo "launcher=$LBUILD"; echo "launcher_file=AetherBlock-Launcher-$LBUILD-Windows.exe"
  echo "file_linux=$LIN_GAME"; echo "size_linux=$LSIZE"
  echo "launcher_linux=$LBUILD"; echo "launcher_file_linux=AetherBlock-Launcher-$LBUILD-Linux"
  echo "---"; cat CHANGELOG.txt
} > "$OUT/latest.txt"

# also keep a copy inside the repository for GitHub (raw download)
mkdir -p release
rm -f release/AetherBlock-*.exe release/AetherBlock-*-Linux release/AetherBlock-Launcher-* "release/AetherBlock Launcher.exe" release/AetherBlock\ Launcher-*
cp "$OUT/$WIN_GAME" "$OUT/$LIN_GAME" "$OUT/latest.txt" release/
cp "$OUT/AetherBlock Launcher-Windows.exe" "$OUT/AetherBlock Launcher-Linux" "$OUT/AetherBlock Launcher-Linux.tar.gz" release/
cp "$OUT/AetherBlock Launcher-Windows.exe" "release/AetherBlock-Launcher-$LBUILD-Windows.exe"
cp "$OUT/AetherBlock Launcher-Linux" "release/AetherBlock-Launcher-$LBUILD-Linux"
chmod 755 release/*-Linux "release/AetherBlock Launcher-Linux"
ls -la "$OUT"
