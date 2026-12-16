# AetherBlock

An original voxel sandbox game written from scratch in Rust (miniquad + glam), inspired by Minecraft and Hytale.

- Realistic 256-block tall worlds: continents, plains, huge mountains, rivers, caves, geodes
- HDR rendering with sun/moon shadows, bloom, light rays, coloured block light
- Flowing water and lava, 3D decorative models, procedural sounds and music

## Play

Download **`release/AetherBlock Launcher.exe`**, put it in its own folder and run it:
click **INSTALL**, then **PLAY**. The launcher checks this repository for new versions
and updates the game with one click (worlds and settings are kept).

## Build

```
cargo build --release                                   # native
cargo build --release --target x86_64-pc-windows-gnu    # Windows (mingw)
scripts/publish.sh                                      # build + stage a release
```
