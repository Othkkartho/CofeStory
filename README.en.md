# CofeStory

[한국어](README.md) | **English**

CofeStory is a home-brewing app that covers everything from pour-over recipes to the notes you take on each cup. Run the server on your PC or NAS and open it in a browser. Your data stays on your own device.

## Key Features

- **Recipes, timer, and brewing notes**: a two-track timer that guides each pour and switch change, plus automatic extraction yield (EY) from TDS
- **Variation recipes**: add ingredients such as milk, condensed milk, or tonic water, and choose whether they go in before or after brewing
- **Timer time marks**: pour starts and finishes, valve changes, and the target time on a single time axis
- **Recipe search and filters**: search by multiple words or Korean initial consonants, and filter by dripper or dripper type
- **Bean `#number` archiving**: each new bean is numbered `#1`, `#2`, and so on. Numbers are never reused, even after deletion, and bean pickers list the newest numbers first
- **Grinder calibration**: convert between decimal clicks and microns in either direction
- **Live updates**: changes made on another device or by AI appear without a refresh
- **Home screen**: start from your record counts and shortcuts on both desktop and mobile, with five bottom tabs on mobile
- **Calendar popover**: a built-in date picker that works the same way in every browser, including Safari
- **Cloud sync**: connect Google Drive, OneDrive, or Dropbox through a synced folder or an API key. WebDAV and local folders are also supported
- **AI / MCP integration**: use the in-app AI assistant, or connect MCP clients such as Claude Desktop

## Preview

The app's interface is in Korean.

| Home | Timer |
| :---: | :---: |
| ![Home screen with record counts and feature shortcuts](crates/cofestory-ui/assets/manual/home.png) | ![Brewing timer with a drip track, a switch track, and time marks](crates/cofestory-ui/assets/manual/timer.png) |
| *Record counts and shortcuts* | *Drip and switch tracks with time marks* |

| Recipes | Brewing Notes |
| :---: | :---: |
| ![Detail view of a café au lait variation recipe](crates/cofestory-ui/assets/manual/recipes.png) | ![Brewing notes with TDS, extraction yield, and a radar chart](crates/cofestory-ui/assets/manual/notes.png) |
| *A variation recipe and its brew steps* | *TDS, extraction yield, and a flavor chart* |

| Beans | Mobile |
| :---: | :---: |
| ![Bean list with numbered cards](crates/cofestory-ui/assets/manual/beans.png) | <img src="crates/cofestory-ui/assets/manual/mobile-home.png" alt="Mobile home screen with five bottom tabs" width="180" /> |
| *Automatically numbered beans* | *Mobile home with five bottom tabs* |

## Quick Start

### 1. Run the server

Download the file for your system from the [latest release](https://github.com/Othkkartho/CofeStory/releases/latest), extract it, and run the command from that folder.

| OS | File | Run |
| :--- | :--- | :--- |
| Windows | `cofestory-server-windows-x86_64.zip` | `.\cofestory-server.exe --open` |
| macOS | `cofestory-server-macos-universal.tar.gz` | `./cofestory-server --open` |
| Linux (x86_64) | `cofestory-server-linux-x86_64.tar.gz` | `./cofestory-server --open` |

If macOS shows a security warning, run `xattr -d com.apple.quarantine cofestory-server` first.

**Docker (NAS or home server)**

```bash
git clone https://github.com/Othkkartho/CofeStory.git
cd CofeStory
cp docker/.env.example docker/.env
docker compose -f docker/docker-compose.yml up --build -d
```

### 2. Open it in a browser

- On the same computer: <http://localhost:3000> (opens automatically with `--open`)
- On your phone: `http://<your PC or NAS IP>:3000`, connected to the same Wi-Fi

> The web interface has no login, so keep it on your local network and do not expose it directly to the internet.

See the [User Manual](docs/USER_MANUAL.en.md) to change the port or data location, or to set up cloud sync.

## Documentation

- [User Manual](docs/USER_MANUAL.en.md): installation, features, and FAQ
- [User Manual (Korean)](docs/USER_MANUAL.md)
- [Software Design](docs/SW_DESIGN.md): architecture, data model, and API
- [Changelog](CHANGELOG.md) · [Contributing Guide](CONTRIBUTING.md)

## For Developers

CofeStory is a 100% Rust (Edition 2024) workspace.

| Crate | Responsibility |
| :--- | :--- |
| `crates/cofestory-core` | Domain models and calculations |
| `crates/cofestory-storage` | SQLite (`sqlx`), cloud sync (`opendal`), AI/MCP |
| `crates/cofestory-ui` | Leptos CSR (WASM) frontend |
| `crates/cofestory-server` | Axum server with the UI embedded (`rust-embed`) |
| `crates/cofestory-app` | Tauri v2 desktop app (not included in releases; build from source) |

To run from source, build the UI first.

```bash
rustup target add wasm32-unknown-unknown
cargo install trunk --locked

cd crates/cofestory-ui
trunk build --release --no-default-features --features web
cd ../..
cargo run --release -p cofestory-server -- --open
```

Verification commands:

```bash
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
```

## License

[MIT License](LICENSE)
