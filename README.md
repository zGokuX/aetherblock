# AetherBlock

An original voxel sandbox game written from scratch in Rust (miniquad + glam), inspired by Minecraft and Hytale.

- Realistic 256-block tall worlds: continents, plains, huge mountains, rivers, caves, geodes
- HDR rendering with sun/moon shadows, bloom, light rays, coloured block light
- Flowing water and lava, 3D decorative models, procedural sounds and music

## Play

Pick the launcher for your system from the `release/` folder, put it in its own folder and run it:

- **Windows:** `AetherBlock Launcher-Windows.exe`
- **Linux:** `AetherBlock Launcher-Linux.tar.gz` (unpack it and run `AetherBlock Launcher-Linux`;
  if you download the bare `AetherBlock Launcher-Linux` instead, allow it to run first:
  `chmod +x "AetherBlock Launcher-Linux"`). Needs a 64-bit distribution from 2018 or newer
  (glibc 2.28+), OpenGL 3, `curl` and ALSA (`libasound2`, present on every desktop install).

Click **INSTALL**, then **PLAY**. The launcher checks this repository for new versions
and updates the game (and itself) with one click (worlds and settings are kept).

## Build

```
cargo build --release                                   # native
cargo build --release --target x86_64-pc-windows-gnu    # Windows (mingw)
cargo zigbuild --release --target x86_64-unknown-linux-gnu.2.28   # Linux (old glibc)
scripts/publish.sh                                      # build both + stage a release
```

## Multiplayer (v0.6+)

- Sign in with a Google account in the launcher and choose a unique player name (session lasts 90 days).
- Add friends in the launcher; in game, **Esc → Open to Friends**, then **Invite Friends**.
- Friends join from **Multiplayer** in the main menu (invites, friends' open worlds or a 6-letter code).
- The host's game is the authority; a small Cloudflare Worker (`server/`) handles accounts, friends and relays game traffic. Cloudflare deploys it automatically from this repository (Workers Builds, root directory `server`). Google sign-in uses the `GOOGLE_CLIENT_ID` variable and the encrypted secret `GOOGLE_CLIENT_SECRET`.
