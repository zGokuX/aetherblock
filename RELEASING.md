# Releasing a new version

1. Bump `version` in `Cargo.toml`.
2. Add the notes at the top of `CHANGELOG.txt`.
3. Run `scripts/publish.sh` (builds Windows exes, writes `release/latest.txt` with version, file and size).
4. Commit and push to `main`.

Launchers read `release/latest.txt` from
`https://raw.githubusercontent.com/zGokuX/aetherblock/main/release/` at start-up and every 5 minutes,
download the new `AetherBlock-<version>.exe`, check its size and MZ header, and install it into `game/`.
A local `updates/` folder next to the launcher is used as a fallback source.
