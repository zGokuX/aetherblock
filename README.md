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
  `chmod +x "AetherBlock Launcher-Linux"`). Nothing else to install.

Click **INSTALL**, then **PLAY**. The launcher checks this repository for new versions
and updates the game (and itself) with one click (worlds and settings are kept).

## Hosting with port forwarding (optional)

Friends normally join your world through the AetherBlock server: nothing to set up, works on every
connection. If you can open ports on your router you can also let them connect straight to your PC:

1. Open your world to friends, then in the pause menu go to **Invite Friends** and turn on
   **Direct connections (port 25570)**. Allow AetherBlock through the firewall if Windows asks.
2. On your router, forward **TCP port 25570** to your PC.
3. The game shows your address in the chat ("Friends can also join at ..."). Friends type it in
   **Multiplayer > Join with a code or an IP address**.

Only your friends (or people you invited) can join, as always. This does not work if your internet
provider uses CGNAT (common on FWA and some mobile/fibre lines): then keep using the normal way.

## Dedicated server

Like a Minecraft server: a world that runs on its own, without anyone playing it on that computer.
It uses the account signed in on the launcher (sign in there once).

Windows (from the launcher folder; the server opens its own console window):

    game\AetherBlock.exe --server --world "My World"

Linux:

    ./game/AetherBlock --server --world "My World"

- `--world "name"`: which world (default: the last one played)
- `--new "name"` makes a new world (`--mode survival`, `--seed text` optional)
- `--port 25570`: the port players connect to

Join it from the game in **Multiplayer > Join with a code or an IP address**: `localhost` on the
same computer, the server's address from anywhere else (forward TCP port 25570 on the router).
Friends can also use the normal **Join** button. Console commands: `list`, `say <text>`,
`kick <name>`, `ban <name>`, `save`, `stop`. The world is saved every 5 minutes and when the
server stops (also when its window is closed or Ctrl+C is pressed).

## System requirements

|                  | Minimum | Recommended |
|------------------|---------|-------------|
| **OS (Windows)** | Windows 10 64-bit | Windows 10 / 11 64-bit |
| **OS (Linux)**   | 64-bit distribution from 2018 or newer (glibc 2.28+, e.g. Ubuntu 18.10, Debian 10, Fedora 29), X11 or Wayland (XWayland) | Ubuntu 22.04+, Debian 12+, Fedora 38+, Linux Mint 21+ or similar |
| **CPU**          | 64-bit dual-core, 2 GHz | Quad-core, 3 GHz or faster (the world is generated on all cores) |
| **Memory (RAM)** | 4 GB | 8 GB or more |
| **Graphics**     | OpenGL 3.1 (integrated graphics from 2012 on, e.g. Intel HD 4000, AMD Radeon HD 7000) | Dedicated graphics such as NVIDIA GTX 1050 / AMD RX 560 or newer, or recent integrated graphics (Intel Iris Xe, AMD Radeon 680M) |
| **Storage**      | 200 MB free | 1 GB free (worlds grow as you explore) |
| **Sound**        | Optional (Linux: ALSA, PulseAudio or PipeWire) | Any sound card or headphones |
| **Internet**     | Only for sign-in, friends, multiplayer and updates; single player works offline | Broadband for multiplayer |
| **Screen**       | 800 x 600 | 1920 x 1080 |

On the minimum setup, lower the render distance and turn off shadows, bloom and light rays in
**Options > Video** (or pick a lower quality preset). The game measures your PC on first start and picks
settings for it. These figures are estimates: if AetherBlock runs on less, great - please tell us.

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
