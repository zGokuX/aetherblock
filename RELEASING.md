# Releasing a new version

1. Bump `version` in `Cargo.toml`.
2. Add the notes at the top of `CHANGELOG.txt`.
3. Run `scripts/publish.sh` (builds the Windows and Linux programs, writes `release/latest.txt`:
   `file`/`size`/`launcher_file` for Windows, `file_linux`/`size_linux`/`launcher_file_linux` for Linux).
4. Commit and push to `main`.

Launchers read `release/latest.txt` from
`https://raw.githubusercontent.com/zGokuX/aetherblock/main/release/` at start-up and every 5 minutes,
download the new `AetherBlock-<version>-Windows.exe` (or `-Linux`), check its size and its MZ/ELF
header, and install it into `game/` (`AetherBlock.exe` on Windows, `AetherBlock` on Linux).
A local `updates/` folder next to the launcher is used as a fallback source.
