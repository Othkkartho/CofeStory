# Changelog

All notable changes to this project will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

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
