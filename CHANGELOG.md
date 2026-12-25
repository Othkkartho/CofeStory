# Changelog

All notable changes to this project will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [0.2.0] - 2026-12-25

### Added
- **Equipment & Bean Management tab** (`기물/원두`): CRUD for owned grinders, drippers (with switch-dripper flag), filters, and coffee beans (name, roastery, roast date, roast level, memo).
- **Auto-saving equipment** (`ensure_equipment`): typing a new grinder, dripper, or filter name in a recipe (or cupping note) automatically stores it in Equipment for reuse (case-insensitive deduplication).
- **Extended Recipe schema**: optional grinder & filter, grind setting min/max and micron min/max range (`GrindSpec`), water temperature min/max range, per-pour agitation checkbox (default off) + note, switch dripper valve state (`open`/`closed`) + open-after seconds, and per-pour temperature override.
- **Interactive SCA Coffee Taster's Flavor Wheel** (`플레이버 휠` tab + modal picker inside cupping notes): 3-tier sunburst SVG wheel (9 families, 27 subcategories, ~100 descriptors) with Korean/English live search inspired by [Not Bad Coffee](https://notbadcoffee.com/flavor-wheel-en/).
- **SQLite migration `0002_v0_2_0_extensions.sql`** and `SyncSnapshot` schema v2 with LWW merge support for `equipment` and `beans`.
- Brew timer live cues for step agitation, switch state/release timing, and step temperature overrides.

### Changed
- **Cupping Notes**: optional actual grinder/filter/micron, beverage yield (`actual_yield_g` + derived yield ratio), 3-axis taste scores (`산미`, `단맛`, `쓴맛`, `1.0..=5.0`) with SVG triangle chart, **100-point overall score** (`0.0..=100.0`), and renamed `다음 추출 조절 메모` → **`커핑 메모`** (`cupping_memo`, serde-aliased to `next_adjustment` for backward compatibility).
- Disabled the default browser context menu across non-editable UI areas (preserving right-click paste inside `<input>` and `<textarea>`).

## [0.1.1] - 2026-12-25

### Fixed
- Added explicit `script-src 'self' 'wasm-unsafe-eval'` and `style-src 'self' 'unsafe-inline'` directives (plus `tauri:` / `http://tauri.localhost` origins) to `crates/cofestory-app/tauri.conf.json` CSP so the embedded WASM frontend executes inside standalone Tauri v2 binaries instead of hanging on the loading screen.
- Added `SqliteRepository::connect_path(&Path)` using `SqliteConnectOptions::new().filename(path)` and switched `cofestory-app` to it for reliable Windows path handling (spaces, backslashes, Unicode).
- Replaced `&()` with an empty object (`EmptyArgs {}`) for zero-argument Tauri IPC calls (`health_check`, `list_recipes`).

### Changed
- Added `custom-protocol = ["tauri/custom-protocol"]` feature to `crates/cofestory-app/Cargo.toml` for self-contained local release builds via `cargo build --release -p cofestory-app --features custom-protocol`.
- Removed the Android APK build job from `.github/workflows/release.yml` (temporarily deferred).

## [0.1.0] - 2026-12-22

### Added
- Full 5-crate Rust workspace (`cofestory-core`, `cofestory-storage`, `cofestory-ui`, `cofestory-server`, `cofestory-app`).
- Pure Rust domain models (`Recipe`, `PourStep`, `CuppingNote`, `CuppingScores`, `RoastLevel`), automatic ratio/error calculations, pour schedule builder, and deterministic LWW sync merge with tombstones.
- Local-First SQLite repository (`sqlx` runtime queries + automatic migrations) and Apache OpenDAL cloud sync (`LocalFs`, `WebDAV`, `GoogleDrive`, `OneDrive`, `Dropbox`).
- Leptos CSR WASM frontend with Trunk bundling, responsive desktop/mobile layout, 3-state light/dark theme, native `<dialog>` confirmations, pour-by-pour brew timer, 7-axis SVG cupping radar chart, and remote NAS URL switcher.
- Axum REST API server embedding built WASM assets via `rust-embed`.
- Tauri v2 desktop/mobile wrapper exposing IPC commands matching the REST API.
- Multi-stage Dockerfile, NAS `docker-compose.yml`, and GitHub Actions CI/CD workflows.

### Changed
- Normalized software design specification to `docs/SW_DESIGN.md` with `CuppingNote` soft-delete/audit fields, `PourStep.interval_sec` semantics, and dual-mode `ApiClient` design.
- Updated repository templates, license, code of conduct, and contributing guide for CofeStory.
