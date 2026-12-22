# Contributing to CofeStory

Thank you for your interest in contributing to **CofeStory**!  
Whether you are reporting a bug, proposing an architectural improvement, refining documentation, or submitting a pull request, your contributions help make CofeStory a fast, reliable, local-first pour-over recipe and cupping note app across Desktop, Mobile, and self-hosted Web.

Please take a moment to review these guidelines before making your first contribution.

> **Key Reference Documents**
> - [README.md](README.md) — Project overview, architecture summary, and usage
> - [CODE_OF_CONDUCT.md](CODE_OF_CONDUCT.md) — Community standards
> - [docs/SW_DESIGN.md](docs/SW_DESIGN.md) — Full software architecture and data model design
> - [CHANGELOG.md](CHANGELOG.md) — Release history

---

## Table of Contents

1. [Code of Conduct](#1-code-of-conduct)
2. [Reporting Issues & Security Concerns](#2-reporting-issues--security-concerns)
3. [Development Environment](#3-development-environment)
4. [Workspace Structure](#4-workspace-structure)
5. [Code Style & Cross-Platform Guidelines](#5-code-style--cross-platform-guidelines)
6. [Testing & Local Verification](#6-testing--local-verification)
7. [Git Workflow, Commits & Pull Requests](#7-git-workflow-commits--pull-requests)
8. [Versioning Policy](#8-versioning-policy)
9. [License](#9-license)

---

## 1. Code of Conduct

All contributors and maintainers are expected to abide by our [Code of Conduct](CODE_OF_CONDUCT.md) across all project spaces.

---

## 2. Reporting Issues & Security Concerns

Before opening a new issue, please search existing issues to check whether the problem or suggestion has already been reported.

- **Bug Reports (`[BUG]`)**: Use the [Bug Report template](.github/ISSUE_TEMPLATE/bug_report.md).
  - Include your OS/architecture, CofeStory version, execution mode (`Tauri App` / `Axum Web Server`), and storage/sync backend.
  - **Important**: Always redact OAuth tokens, passwords, API secrets, and personal notes before attaching logs or screenshots.
- **Feature Requests (`[FEAT]`)**: Use the [Feature Request template](.github/ISSUE_TEMPLATE/feature_request.md).
- **Security Issues**: Please **do not** open public GitHub issues with exploit details. Report vulnerabilities privately to `@Othkkartho` via GitHub.

---

## 3. Development Environment

| Tool | Purpose |
| :--- | :--- |
| **Rust** (`rustup`, `cargo`, 2024 edition) | Workspace crates, SQLite storage, Axum server, Tauri app, and tests |
| **`wasm32-unknown-unknown` target** | Compiling `cofestory-core` and `cofestory-ui` to WebAssembly |
| **Trunk** (`trunk`) | Building and bundling the Leptos CSR frontend (`crates/cofestory-ui`) |
| **Docker** (optional) | Building and running the self-hosted NAS container |

**OS-Specific Tauri v2 Dependencies:**
- **Windows**: Microsoft Edge WebView2 Runtime, Visual Studio Build Tools (Desktop development with C++)
- **macOS**: Xcode Command Line Tools (`xcode-select --install`)
- **Linux (Ubuntu/Debian)**: `build-essential`, `pkg-config`, `libssl-dev`, `libgtk-3-dev`, `libwebkit2gtk-4.1-dev`, `libayatana-appindicator3-dev`, `librsvg2-dev`

---

## 4. Workspace Structure

```text
CofeStoryProject/
├── Cargo.toml                  # Cargo workspace root
├── .github/
│   ├── ISSUE_TEMPLATE/         # Bug report and feature request templates
│   ├── pull_request_template.md
│   └── workflows/              # CI and Release workflows
├── crates/
│   ├── cofestory-core/         # Pure Rust domain models, brew calculations, LWW merge
│   ├── cofestory-storage/      # SQLite (sqlx) repository & OpenDAL cloud sync
│   ├── cofestory-ui/           # Leptos CSR WASM frontend + Modern CSS
│   ├── cofestory-server/       # Axum REST API server with embedded UI assets
│   └── cofestory-app/          # Tauri v2 native desktop/mobile wrapper
├── docker/                     # Dockerfile & docker-compose.yml for NAS deployment
└── docs/
    └── SW_DESIGN.md            # Software design document
```

---

## 5. Code Style & Cross-Platform Guidelines

- **Google Style Guides**: Follow the [Google Style Guides](https://google.github.io/styleguide/) conventions.
- **Error Handling**: Use `thiserror` in library crates (`core`, `storage`) and `anyhow` or structured JSON/IPC errors in binary crates (`server`, `app`). Avoid `.unwrap()` and `.expect()` in production code.
- **Crate Boundaries**: Keep `crates/cofestory-core` free of platform-specific APIs so it compiles on Native, Server, and WASM targets.

---

## 6. Testing & Local Verification

Every new feature or bug fix should include corresponding unit tests. Before opening a Pull Request, run:

```bash
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
cargo check -p cofestory-core --target wasm32-unknown-unknown
cargo check -p cofestory-ui --target wasm32-unknown-unknown --no-default-features --features web
cargo check -p cofestory-ui --target wasm32-unknown-unknown --no-default-features --features tauri
```

To rebuild the embedded UI bundle:

```bash
cd crates/cofestory-ui && trunk build --release
```

---

## 7. Git Workflow, Commits & Pull Requests

- **Default Branch (`main`)**: Direct pushes to `main` are prohibited. Create a feature/fix branch from `main`.
- **Commit Messages**: Follow [Conventional Commits 1.0.0](https://www.conventionalcommits.org/en/v1.0.0/).
- **Pull Requests**: Target `main` and write PR titles/descriptions in English using [.github/pull_request_template.md](.github/pull_request_template.md).

---

## 8. Versioning Policy

CofeStory follows [Semantic Versioning 2.0.0](https://semver.org/) (`MAJOR.MINOR.PATCH`).

---

## 9. License

By contributing to CofeStory, you agree that your contributions will be licensed under the [MIT License](LICENSE).
