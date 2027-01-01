# Changelog

All notable changes to this project will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [0.4.5] - 2027-01-01

### Added
- **Recipe Dripper Filters (`레시피`)**: added **드리퍼** and **드리퍼 종류** (`콘`, `플랫바텀`, `하이브리드`, `스위치`) filters, persisted in `RecipeFilterState`. The type comes from the registered equipment shape, falling back to the dripper name.
- **Hangul Choseong (초성) Search**: recipe search now matches multiple tokens LIKE-style in any order and supports initial consonants (e.g., `ㅋㄹㄹㅁㅌ` finds `클라리멘토`), via `cofestory-core::search`.

### Changed
- **Default Screen**: the app now opens on **홈 (Home)** on both desktop and mobile.
- **Bean Selector Order**: bean dropdowns default to `archive_number DESC`, then `created_at DESC` (`sort_beans_for_picker`); unnumbered beans come last.
- **Grinder Detail Modal (`기물 관리`)**: removed the calibration anchor chips below the slider.
- **Version Label**: `APP_VERSION_LABEL` is now derived from `CARGO_PKG_VERSION`.
- **Server-Only Releases**: the release workflow now builds and publishes only `cofestory-server` binaries (Linux musl, Windows x86_64, macOS Universal). The desktop Tauri app build job was removed.

### Fixed
- **Recipe Form Alignment (`레시피`)**:
  - Moved the filter compatibility hint into a `!` `InfoTip`.
  - Placed the `총 추출 시간 (선택)` mode toggle right beside its label.
  - Moved `교반 진행` in pour steps to the label row with a font-sized checkbox, and unified input heights.

## [0.4.4] - 2027-01-01

### Added
- **Automatic Bean Archive Numbers (`원두 관리`)**: new beans get a permanent `#N` label (`#1 - 원두 이름`) from a monotonic SQLite counter (`app_sequences`, migration `0014_v0_4_4_archive_and_revision.sql`). Numbers are never reused after deletion, and existing beans are numbered in creation order. Includes an on/off toggle (`bean_archive_numbering`) and `#1`/`1` search.
- **Bean Lookup by Number over AI/MCP**: `list_beans` and `get_bean` accept `archive_number` and `#N` queries.
- **Live UI Updates Without Refresh**: added a trigger-maintained `db_revision` table, `GET /api/revision`, and `GET /api/events` (SSE), with polling fallback, so changes from other devices, sync, and external `--mcp` processes appear automatically.
- **Mobile Home & Navigation**: added a Home dashboard, a fixed 5-tab bottom bar (`홈`/`브루잉`/`관리`/`유틸`/`설정`), contextual sub-tabs, and safe-area support (`viewport-fit=cover`).
- **Tutorial & In-App Manual**: added a 5-step first-visit tutorial (`tutorial_completed`) and a `?` manual modal, both reopenable from Settings.
- **Cross-Platform Server Releases**: `cofestory-server` now ships for Windows x86_64 (`.zip`) and macOS Universal (`.tar.gz`) alongside static Linux musl.
- **`--open` Flag**: `cofestory-server --open` (or `COFESTORY_OPEN_BROWSER=true`) opens the web UI in the default browser.
- **User Manual**: added `docs/USER_MANUAL.md` (Korean).

### Changed
- **Decimal Grinder Calibration (`기물 관리`)**: max clicks, calibration points, and the click ↔ micron converter now support `0.1` click steps. Existing integer data remains compatible.
- **Grinder Detail Modal**: closes only through its `닫기` button to prevent accidental dismissal.
- **Settings Redesign**: reorganized into 4 tabs (`일반`/`동기화`/`백업`/`AI 연동`) and merged Google Drive and OpenDAL backends into one Cloud Sync card.
- **Simplified Execution**: removed the execution-mode and remote-server UI in favor of running the server and opening a browser. The web build always uses its own server.
- **Leaner UI Copy**: shortened descriptions and moved secondary help into `!` tooltips.
- **Documentation**: rewrote `README.md` around the server-and-browser workflow and updated `docs/SW_DESIGN.md`.

### Fixed
- **Pour Timeline Colors**: defined the missing `--positive` CSS variable so the finish dot and positive highlights render in light and dark themes.
- **Server Shutdown with Open Tabs**: shutdown no longer waits indefinitely on live event streams, so sync-on-exit still runs.

## [0.4.3] - 2027-01-01

### Added
- **Grinder Click ↔ Micron Calibration & Interactive Detail View (`기물 관리`)**:
  - Added optional `grinder_calibration` (`max_clicks` + 3 `(click, micron)` anchor points) to `EquipmentItem` (SQLite migration `0013_v0_4_3_grinder_calibration.sql`).
  - Uses piecewise linear interpolation/extrapolation across the 3 anchor points to convert clicks (`0..=max_clicks`) ↔ microns bidirectionally.
  - Added a **"자세히 보기"** modal on grinder cards with a live click slider/input and micron input (no static table). Uncalibrated grinders still save cleanly and show `—` for microns.
- **Per-Category Field Editor for Recipes (`레시피`)**:
  - Added `RecipeFieldConfig` to `UserPreferences` (persisted in SQLite) and placed a category-scoped **"필드 편집"** button inside each of the 3 optional categories (`기물 · 물 추천`, `기본 추출 조건`, `차수별 추출 · 타임라인`). Memo stays always visible without a field editor button.
- **Automatic AI Model Discovery, Searchable Model Selector & Thinking Level (`AI 연동`)**:
  - Registering/saving an API key (or clicking **"키로 모델 조회"**) now queries available models directly from Claude (`/v1/models`), Gemini (`models?pageSize=100`, filtered to `generateContent`), OpenAI (`/v1/models`, excluding non-chat models), and Local LLM servers.
  - Replaced the plain model text box with a searchable **`ComboBox`** and added **`Thinking Level`** (`자동`/`끄기`/`낮음`/`보통`/`높음`) across AI Settings, plus a unified compact **Model & Thinking Picker** popover inside **`유틸 → AI 어시스턴트`** (provider icons, search, `↻` refresh, active checkmark, and `›` Thinking Level sub-panel) with automatic fallback if a model rejects thinking parameters.
- **Image & File Attachments in AI Assistant (`유틸 → AI 어시스턴트`)**:
  - Added multi-file upload (`📎 파일·이미지`) and screenshot clipboard paste (`Ctrl+V`) supporting images, PDFs (cloud providers), and text files (`.txt`, `.md`, `.csv`, `.json`, etc.) up to 5 files / 15MB each.
  - Added clear Korean error handling and guidance when a Local LLM does not support image (Vision) input or binary PDF attachments.

### Fixed
- **Hidden Fields Strictly Obeyed While Preserving DB Values (`원두 관리` · `레시피`)**: removed `|| !field.is_empty()` overrides so fields turned off in `필드 편집` stay hidden in both edit forms and detail views even when they have values. Existing values remain intact in SQLite and reappear when the field is turned back on.
- **Per-Category Field Editor for Beans (`원두 관리`)**: replaced the single bottom `필드 편집` button with category-scoped **"필드 편집"** buttons under each of the 3 optional categories (`생두 · 산지 정보`, `로스팅 정보`, `원두 품질 지표`), with category-scoped **"이 분류 기본값 복원"**. Memo stays always visible without a field editor button.
- **Decimal (`.5`) Typing in Brewing Notes (`브루잉 노트`)**: enhanced `DecimalInput` with `step_units`, string `id`, and `aria_describedby`, and replaced raw `<input type="number" step="0.5" | step="0.1">` fields for water temperature, overall score, 5 standard taste scores, and 8 CoE scores so `.5` and decimal values can be typed directly without WebView2/Chromium clearing them.

## [0.4.2] - 2026-12-31

### Fixed
- **Internal Network (LAN / NAS) HTTP Access for MCP & AI Endpoints**: `/mcp` and `/api/ai/v1/*` now allow plain HTTP requests from loopback (`localhost`, `*.localhost`, `127.0.0.0/8`, `::1`), RFC 1918 private IPv4 (`10.0.0.0/8`, `172.16.0.0/12`, `192.168.0.0/16`), link-local (`169.254.0.0/16`, `fe80::/10`), CGNAT/Tailscale (`100.64.0.0/10`), IPv6 ULA (`fc00::/7`), IPv4-mapped private IPv6, single-label internal hostnames (e.g., `nas`, `synology`), and local suffixes (`.local`, `.lan`, `.home`, `.home.arpa`, `.internal`, `.localdomain`). Public domains and public IPs continue to require HTTPS (`426 Upgrade Required`), and Bearer token enforcement remains active whenever configured.
- **Dynamic NAS/LAN Origin in Server Runtime & OpenAPI**: `/api/ai/config` (`runtime.local_mcp_url`) and `/api/openapi.json` now reflect the incoming `Host` header (using `http://` for local/private hosts over HTTP) instead of hardcoding `127.0.0.1` or assuming `https://`.
- **PC Client AI Settings Snippets**: the `PC 클라이언트` tab now derives the endpoint URL from `RemoteHttp`, server runtime URL, or `window.location.origin`, updates the bridge copy for server/NAS mode, includes `Authorization: Bearer <YOUR_COFESTORY_API_TOKEN>` when a Bearer token is configured, and provides `npx -y mcp-remote ... --allow-http` bridge snippets for Claude Desktop and ChatGPT Desktop when connected to a NAS/server.

## [0.4.1] - 2026-12-31

### Fixed
- **Static Linux (`musl`) Server Binary**: switched `cofestory-server` Linux builds in CI, Release, and Docker to a fully static `x86_64-unknown-linux-musl` binary (`+crt-static`) with `ring` replacing `aws-lc-rs`/`aws-lc-sys` (`rustls` + `tokio-rustls`). Fixes runtime failures such as `GLIBC_2.38 not found` on older Linux distributions and NAS environments.
- **CI/CD Zero Node 20 Warnings**: upgraded GitHub Actions to current Node 24 / composite releases (`actions/checkout@v7`, `actions/upload-artifact@v7`, `actions/download-artifact@v8`, `softprops/action-gh-release@v3`, and `taiki-e/install-action@v2` replacing `jetli/trunk-action@v0.4.0`).
- **Docker Base Images**: upgraded `docker/Dockerfile` from Debian Bookworm to `rust:1-alpine` (builder) and `alpine:3` (runtime).
- **WASM-only UI Dependency Warnings**: moved `console_error_panic_hook` and `gloo-timers` under `[target.'cfg(target_arch = "wasm32")'.dependencies]` in `crates/cofestory-ui/Cargo.toml` to eliminate `unused_dependencies` warnings on host targets.

### Changed
- Upgraded `rand` (`0.8` → `0.9`) and updated compatible crates in `Cargo.lock` to their latest releases while keeping zero `openssl-sys`/`native-tls`/`aws-lc-sys` dependencies.

## [0.4.0] - 2026-12-31

### Added
- **Unified AI Integration (PC Local Clients & External Cloud Clients)**:
  - **PC Local Clients** (Claude Desktop, ChatGPT Desktop, Gemini CLI, Antigravity, Local LLMs):
    - Added `--mcp [--db <path>]` stdio JSON-RPC 2.0 mode to both `cofestory-server` and `cofestory-app` (Tauri desktop binary targeting the user's real SQLite database).
    - Added an optional loopback-only (`127.0.0.1:<port>`, default `37210`) **Local MCP HTTP + OpenAPI Bridge** in `cofestory-app` (toggleable ON/OFF in Settings).
    - Added **Local LLM (OpenAI-compatible)** support (`Ollama`, `LM Studio`, `Open WebUI`, etc.) with quick presets, live connectivity probe & model discovery (`/models` + Ollama `/api/tags` fallback), optional API key, and graceful fallback when a local model does not support tool calling.
  - **External Cloud Clients** (Claude, ChatGPT, Gemini):
    - Added Streamable HTTP MCP endpoint (`POST /mcp`, `GET /mcp` → `405`, `DELETE /mcp` → `204`, `Mcp-Session-Id` header, protocol negotiation `2025-03-26` & `2024-11-05`) with native `rustls` TLS (`COFESTORY_TLS_CERT_PATH` / `COFESTORY_TLS_KEY_PATH`), HTTPS enforcement (`426` on remote non-HTTPS), and Bearer token authentication.
    - Added OpenAPI 3.1.0 specification (`GET /api/openapi.json`) targeting AI-scoped REST routes (`/api/ai/v1/{recipes,beans,equipment,notes,roasteries}`).
    - Added in-app cloud provider support for Claude (Anthropic), Gemini (Google), and ChatGPT (OpenAI) using OS/encrypted `SecretStore` for API keys and generated Bearer tokens.
- **Permission Model & Read-Only Mode**:
  - AI tools and `/api/ai/v1/*` support **Read + Create + Update** across Recipes, Beans, Equipment, and Brewing Notes (and Read for Roasteries). **Delete tools/endpoints are never exposed.**
  - Added a global **`읽기 전용 모드`** toggle persisted in SQLite and enforced live across MCP stdio/HTTP, OpenAPI/AI-v1 REST, and In-App AI Assistant.
- **Clean Tabbed AI Settings & AI Assistant UI**:
  - Redesigned AI Settings into a compact, uncluttered 3-tab interface (`PC 클라이언트` | `외부 클라이언트` | `앱 내 어시스턴트`) with client selector pills, auto-populated config snippets (using actual executable/DB/URL paths), 1-click Copy buttons, and a one-time Bearer token reveal box.
  - Added **`유틸 → AI 어시스턴트`** chat view with provider selector, starter prompts, live tool-action badges, and automatic data reload after mutations.

## [0.3.0] - 2026-12-31

### Added
- **Recipe Enhancements**:
  - Added single-line `description` (distinct from unlimited `memo`), `water_recommendation` (`PPM` or free-form bottled water `blend`), and per-step `flow_rate_g_per_sec` + `pour_method` (`센터푸어` / `서클푸어`).
  - Added synchronized 2-track `BrewTimerPlan` engine (`Pour`/`Wait`/`Step` segments, contiguous switch valve intervals, transition events, 10-second pre-alerts).
- **4-Category Bean Management & Persistent User Preferences**:
  - Added 16 optional bean fields grouped into 4 collapsible categories (`생두 · 산지 정보 (Crop Info)`, `로스팅 정보 (Roast Info)`, `원두 품질 지표 (Bean Qualities)`, `설명 · 메모 (Description)`) with everyday-consumer defaults.
  - Added a centered **`필드 편집`** button opening a modal dialog to toggle optional bean fields (with a reset-to-default action) and accessible `!` toggletips (`InfoTip`) only on specialist fields.
  - Added persisted **sorting** (`RecipeSortBy` & `BeanSortBy`) including custom user ordering (`↑`/`↓` reorder controls) across both Recipes and Bean Management.
  - Added `user_preferences` SQLite table (`0012_v0_3_0_recipes_beans_prefs.sql`) and `/api/preferences` + Tauri IPC commands so Recipe/Bean filters, sort orders, custom order lists, and Bean field visibility survive app/server restarts.

### Changed
- **Recipe List Card, Detail Modal & Collapsible Form**: simplified list cards to show only recipe title, dripper, and 1-line description; redesigned detail modal with high-contrast hero spec card (including dynamic multi-temp readout like `94/80°C`), color-coded left-accent-bar steps (`푸어` blue, `대기` orange, `밸브` dark) preserving cumulative water weights, and direct timer CTA; organized the Recipe editor into 4 mobile-friendly collapsible categories matching Bean Management.
- **Brewing Note Collapsible Form & Detail Modal**: grouped Brewing Note editor and detail modal into 4 mobile-friendly collapsible categories (`기물 · 분쇄 조건`, `추출 변수 · 수율 계산`, `맛 평가`, `향미 노트 · 커피 메모`) matching Bean Management.
- **Brew Timer UI**: synchronized 2-row timeline (Row 1: blue Pour / orange Wait drip bar + pour method badge; Row 2: switch Closed/Open track) on a single master clock with a pulsing 10-second switch pre-alert countdown.

## [0.2.6] - 2026-12-27

### Added
- **Reorganized navigation (`브루잉` / `관리` / `유틸` / `설정`)**:
  - Grouped `레시피`, `타이머`, and **`브루잉 노트`** (renamed from `커피 노트`) under a collapsible **`브루잉`** section.
  - Renamed `기물/원두` to **`관리`** (`기물 관리`, `원두 관리`).
  - Added a collapsible **`유틸`** section containing **`플레이버 휠`** and the new **`커피 품종`** catalog view.
  - Updated mobile bottom navigation (`<= 820px`) to a clean 4×2 grid for all 8 leaf tabs without horizontal overflow.
- **Coffee Varieties catalog (`커피 품종`)**:
  - Interactive SVG genetic lineage overview modeled on the World Coffee Research (WCR) Coffee Varieties Catalog (`Arabica`, `Robusta`, `C. eugenioides`, `C. congensis` groups).
  - Search and filter by species and genetic group; clicking a variety opens its verified WCR profile page (`https://varieties.worldcoffeeresearch.org/varieties/<slug>`) or catalog page for chart-only breeding accessions, with explicit WCR source attribution.
- **WCR Sensory Lexicon v2.0 detail view in Flavor Wheel**:
  - Embedded all 85 descriptors from the official WCR Sensory Lexicon v2.0 PDF (definition, `Reference`, `Intensity`, `Preparation` rows) inside a responsive container-query table (`@container (width < 520px)` stacked layout) with source attribution.
- **Native external URL opener (`open_external_url`)**:
  - Added a validated `http://`/`https://` `open_external_url` Tauri IPC command (using `open`) and web `window.open` fallback so links work reliably inside Tauri WebView2 (Flavor Wheel, Coffee Varieties, and Bean purchase links).
- **Brewing Note TDS & automatic Extraction Yield (`수율`)**:
  - Added optional `tds_percent` and auto-computed, persisted `extraction_yield_percent` (`0011_v0_2_6_brewing_note_tds_ey.sql`) using `수율(%) = 최종 추출량(g) × 농도(%) / 원두(g)`.
  - Added `format_extraction_yield` (up to 2 decimal places, dropping trailing zero on the 2nd decimal place, e.g. `20.27%`, `20.3%`, `20.0%`).
- **Dual Brewing Note Evaluation Systems (`기존 점수 체계` & `CoE 맛 평가 기준`)**:
  - Added `ScoreSystem` (`standard` / `coe`) and `CoeScores` (8 criteria `0..=8` with descriptions and auto-calculated `종합점수 = 8항목 합계 + 기본 36점`) to `cofestory-core`, backward-compatible with existing notes.
  - Extended `RadarChart` to render both 5-axis Standard pentagons and 8-axis CoE octagons with non-clipping label anchors.
  - Added a default evaluation system selector in Settings (persisted via `localStorage`).
- **Compact Recipe Card Pour-Flow Strip (`RecipeMiniFlow`)**:
  - Added a concise, scannable horizontal flow strip on Recipe cards (e.g., `45g ─ 45s ▸ 60g (105g) ─ 45s ▸ ...`).

### Changed
- **Flavor Wheel UX**: removed the `선택한 향미 노트 (참고용)` panel and updated the external link to [World Coffee Research | Sensory Lexicon](https://worldcoffeeresearch.org/resources/sensory-lexicon).
- **Brewing Note terminology**: renamed `커피 노트` to `브루잉 노트` across sidebar, headers, buttons, dialogs, timer CTA, and toast messages.
- **Precision decimal inputs (`DecimalInput`)**: replaced `<input type="number">` for Brewing Note `커피 양`, `물량`, `최종 추출량` (1 decimal place, `±0.1` steppers) and `농도 · TDS (%)` (2 decimal places, `±0.01` steppers) so typing decimals works reliably in WebView2.
- **Coffee Varieties lineage UX**: made `C. arabica` and `C. canephora` hub circles clickable, auto-scrolled to the search section on selection, and split all bundled series (`ET`, `BP`, `INIFAP`, `TR`, `BRS`, `KR-1~10`, `Roubi 1~10`) into individual variety cards.
- **Korean Sensory Lexicon**: translated all 85 WCR Sensory Lexicon definitions and reference tables (`기준 시료` / `강도` / `준비 방법`) into Korean with an optional collapsible `"WCR 영문 원문 보기"` section.
- **Bean management labels**: renamed `원두 이미지` → `제품 이미지` and `링크` → `제품 링크`.
- **Database export save-location picker**: added destination selection on DB export — native OS Save File dialog (`tauri-plugin-dialog`) in Desktop App mode and File System Access API (`showSaveFilePicker`) in Web mode with `<a download>` fallback.

### Fixed
- **Recipe Pour Timeline left-edge alignment**: aligned `.pour-timeline-time` (`00:00`, `준비`, `추출 완료`) flush-left beneath the `추출 타임라인` heading (with a wider column automatically applied when total time is a range such as `02:20~02:45`).

## [0.2.5] - 2026-12-27

### Added
- **Portable database Export / Import across all execution modes (`Standalone App / Local SQLite`, `Web Server`, `Remote NAS`)**:
  - Added `DbImportMode` (`Merge` LWW / `Replace` atomic restore), `DbSnapshotCounts`, `DbImportRequest`, `DbImportResultDto`, schema version validation (`1..=3`), entity validation, and referential integrity checks (`OrphanCuppingNote`) in `cofestory-core`.
  - Added `replace_snapshot` and `import_database` to `StorageRepository` / `SqliteRepository`, sharing a single transactional `upsert_snapshot_in_tx` helper and never exporting or overwriting local `sync_settings` or OS keychain secrets.
  - Added Axum endpoints (`GET /api/db/export`, `POST /api/db/import`) with a **`64 MiB` `DefaultBodyLimit`** (preventing failures on backups containing lossless bean images >2 MiB) and Tauri IPC commands (`export_database`, `import_database`).
  - Added a dedicated **"데이터베이스 내보내기 / 가져오기 (Import / Export)"** card in Settings displaying the active target mode pill, live record counts, JSON file export download (`cofestory-db-{local|web|remote}-{timestamp}.json`), backup file preview & validation, `Merge`/`Replace` selector, and a `ConfirmDialog` for `Replace` naming the active target mode.
- **Configurable Linux / Docker server mode (`COFESTORY_SERVER_MODE`)**:
  - Added `ServerMode` (`web` default / `api` with aliases `app`, `api_only`, `api-only`, `headless`) to `cofestory-server`. In `api` mode, `/api/*` endpoints remain fully active for native desktop/mobile apps while non-API routes return a clear HTTP `404` JSON response.
  - Added graceful `SIGTERM`/`SIGINT` shutdown (`sync_on_exit_if_enabled` timeout flush) and friendly server mode labels in Settings (`웹 서버 + API (web)` / `앱 전용 API 서버 (api)`).
  - Updated `docker/Dockerfile` (`rust:1-bookworm`, explicit `--features web` UI build, `HEALTHCHECK`), and added `.dockerignore`, `docker/docker-compose.yml`, and `docker/.env.example`.

## [0.2.4] - 2026-12-26

### Added
- **Sync trigger modes, 403/429 daily quota guard & secure Google Drive (`drive.appdata`) loopback OAuth**:
  - Choose between `Manual`, `OnSave`, and `OnExit` cloud sync modes (`0009_v0_2_4_sync_settings.sql`).
  - Automatic same-day pause on HTTP `403` quota / `429` rate-limit errors with an explicit cost-warning consent dialog (`QuotaOverrideRequest`) to re-enable sync for the day.
  - Personal Google OAuth Desktop credentials (`drive.appdata` scope only) with ephemeral `127.0.0.1:0` loopback callback + PKCE (`S256`), silent background `refresh_token` renewal, and OS secret storage (`Windows Credential Manager` / `macOS Keychain` / `AES-256-GCM` local vault, never stored in SQLite or leaked in API responses).
- **Hot / Iced recipe style (`BrewStyle`) & ice weight (`ice_g`)**: added `brew_style` (`hot` / `iced`, default `hot`) and optional `ice_g` (`> 0` when iced, cleared for hot) to `Recipe` (`0008_v0_2_4_recipe_brew_style.sql`). Iced recipes include ice weight in `ref_total_liquid_g()` and `ref_ratio()`, add a `준비 · 서버에 얼음 준비` step to the chronological `PourTimeline`, display `핫` / `아이스` filter & badges in Recipes and Detail modal, and surface an ice prep chip in Brew Timer.

### Changed
- **0.1g precision in Recipes**: updated coffee weight, pour water, ice weight, and target yield range inputs to `step="0.1"` / `min="0.1"` (replacing integer-only yield parsing).
- **Searchable Recipe & Bean selectors (`SearchableSelect`)**: upgraded the Coffee Note editor's base recipe and bean selectors and the Coffee Note list's recipe filter to searchable dropdowns matching the existing `ComboBox` design.
- **Stacked Coffee Note textareas**: placed `향미 노트` directly above `커피 메모` instead of side-by-side.
- **Streamlined list cards + Coffee Note `자세히 보기` modal**:
  - Recipe cards show only concise brew summary chips (`N차`, `원두 Ng`, `물 Ng`, `얼음 Ng` when iced, `1 : N`, `총 추출 시간`) and `분쇄도` (full chronological `PourTimeline` stays in `자세히 보기`).
  - Removed the `복제` button from Recipe list cards and detail modal; upgraded the New Recipe editor's template selector to a searchable `SearchableSelect` that immediately loads the selected recipe.
  - Coffee Note cards use `"{제품 이름} - {섭취 일자}"` titles and show only recipe, consumed date, roastery, coffee memo, and numeric scores (`종합`, `아로마`, `산미`, `단맛`, `쓴맛`, `바디감(무게감)`) alongside the 5-axis radar chart; all remaining brew variables, diffs, and flavor notes open in a native `<dialog>` **`자세히 보기`** modal.
- **5-axis Coffee Note sensory evaluation**: renamed `향` to **`아로마`** (`aroma`) and added **`바디감(무게감)`** (`body`, `#[serde(default = 3.0)]` for seamless compatibility with existing notes), updating `CuppingScores`, `taste_average()`, validation, list/detail score chips, editor 2×3 score grid, and the pentagon `RadarChart`.
- **Next-pour interval semantics & automatic total brew time reconciliation (`0010_v0_2_4_pour_interval_shift.sql`)**:
  - Shifted `PourStep.interval_sec` down by 1 step so step `k` (`1..N-1`) stores the wait time until step `k+1` (**다음 차수 간격**) and the last step stores wait time until brew completion (**완료 대기**).
  - Entering all intervals (including final wait) automatically fills total brew time; entering total brew time while leaving final wait blank automatically calculates the final step wait time on save (and previews it live).
  - Existing recipes are migrated cleanly and idempotently (`pour_interval_v2`) without modifying `updated_at`.
  - Updated `BrewTimerView` total guide calculation and step wait cues to match the new semantics.
- **Run Test CI only on Pull Requests**: removed the `push` (`main`) trigger from `.github/workflows/ci.yml` so merging into `main` triggers only `.github/workflows/release.yml`, while opening or updating PRs to `main` runs the CI test matrix.

### Fixed
- **Cross-platform SQLite migration checksum reconciliation**: added `.gitattributes` (`*.sql text eol=lf`), normalized existing migration files to LF, and reconciled only genuine `CRLF`/`LF` line-ending checksum differences in `_sqlx_migrations` before running `sqlx::migrate!` so Windows/macOS/Linux upgrades never fail on line-ending drift while genuine SQL tampering is still rejected.

## [0.2.3] - 2026-12-26

### Added
- **Recipe total brew time (`total_time_min_sec` / `total_time_max_sec`)**: supports single (`분:초`) and range (`최소 ~ 최대`) modes (`0007_v0_2_3_recipe_total_time.sql`) with validation (`> 0`, `min <= max`).
- **Live chronological pour timeline preview (`PourTimeline`)**: dynamically displays step start times (`00:00`, `00:45`, ...), pour water (`+Xg`), cumulative water (`누적 Yg`), agitation, switch valve state/open-after timing, step temperature overrides, and final extraction goal below the recipe pour editor.
- **Recipe detail modal (`자세히 보기`)**: native `<dialog>` displaying all recipe metadata, full chronological pour timeline, memo, and quick actions (`브루잉 시작`, `복제`, `수정`, `닫기`) without entering edit mode.
- **Persistent `Roastery` entity & inline ComboBox CRUD**: added `roasteries` table (`0005_v0_2_3_roasteries.sql`), automatic backfill from existing beans, REST/IPC endpoints (`/api/roasteries`), and sync snapshot LWW merge. Typing a new roastery when saving a bean auto-saves it; the **`RoasteryComboBox`** supports live search, inline rename (propagating to active beans), and inline soft delete without a separate management page.
- **Segmented `DateInput` (`YYYY-MM-DD`)**: auto-advances focus from Year (4 digits) → Month (`02`–`09` or 2 digits) → Day, supports natural `Tab` ordering, arrow/backspace navigation, paste (`YYYY-MM-DD` / `YYYYMMDD`), clear button, and a native calendar picker button.
- **Template import & duplication**: Recipes and Beans now support loading an existing entry into a new-item editor via a template dropdown (`불러오기`) or card **`복제`** button to edit only changed fields.
- **Auto-dismissing toast notifications**: fixed top-right status notifications auto-dismiss (4s success / 6s error, pausing on hover/focus) and immediately clear when switching tabs or entering/leaving editor views.

### Changed
- **Disabled auto-saving equipment from Recipes**: creating or updating a recipe no longer inserts equipment rows into `equipment`; recipes only browse/select registered equipment or accept arbitrary text names directly (controlled via `ComboBox` `auto_save` prop). Coffee Notes retain auto-save for grinder/filter.
- **Compact `min ~ max` range inputs in Recipes**: replaced stacked min/max fields for grind setting, micron, and water temperature with a single compact 3-column row (`최소 ~ 최대`), and added integer **`ref_yield_g` ~ `ref_yield_max_g`** range support (`0006_v0_2_3_recipe_yield_max.sql`) with range-aware yield ratio and difference calculation (`0.0g` when inside `[min, max]`).
- **Nested sidebar navigation**: split `기물/원두` into collapsible sub-tabs **`기물 관리`** and **`원두 관리`** (with 7-item responsive mobile bottom nav).
- **Clean list-first ↔ dedicated editor views**: Recipes, Coffee Notes, Equipment, and Beans show only search & list by default; clicking `+ ... 추가` or `수정`/`복제` opens a dedicated editor screen (`← 목록으로`).
- **Disabled browser input history popups**: added `autocomplete="off"` across forms and non-password inputs (only persistent DB-backed `RoasteryComboBox` and equipment comboboxes provide reuse suggestions).

## [0.2.2] - 2026-12-25

### Added
- **Coffee Note aroma score & 4-axis radar chart**: added `aroma` (`향`, `1.0..=5.0`) to `CuppingScores` with backward-compatible default (`3.0`) and upgraded the SVG radar chart to 4 axes (`향`, `산미`, `단맛`, `쓴맛`).
- **Coffee consumption date (`consumed_date`)**: defaults to the note registration date and can be customized via an explicit checkbox override in Coffee Notes.
- **Flexible note search, filters & sorting (`NoteSortBy`)**: 2-tier search/filter UI separating text search (product name, roastery, flavor notes, all) from dropdown/date filters (recipe, roast level, consumed date range, created date range), defaulting to `consumed_date DESC, created_at DESC` with ascending/custom sort options.
- **Bean type (`Single` / `Blend`) & blend composition**: added `BeanType` and `BlendComponent { origin_name, percentage }` with live sum readout and strict 100% validation; blend breakdowns render as bar rows inside the **`자세히 보기`** modal.
- **Inventory search & shape filters**: Equipment supports text search plus dripper/filter shape filtering; Beans support 2-tier search by product name, roastery, flavor, roast level, bean type, and roast date range.
- **PR release-environment CI matrix**: `.github/workflows/ci.yml` now tests and builds across Linux (`cofestory-server`), Windows (`x86_64-pc-windows-msvc`), and macOS (`aarch64-apple-darwin` & `x86_64-apple-darwin`) on every PR and push to `main`.
- **SQLite migration `0004_v0_2_2_extensions.sql`**.

### Changed
- **Renamed UI terminology**: `"커핑 노트"` → **`"커피 노트"`**, `"원두 이름"` → **`"제품 이름"`**, `"다 마심"` → **`"원두 소진"`**, `"커피 마신 일자"` → **`"커피 섭취 일자"`**.
- **UI polish**: removed `D+N일` from the Coffee Note bean selector (`제품 이름 (로스터리)`), aligned recipe grind/micron/water temperature inputs in a symmetric 2-column grid (3 rows), and vertically centered compact pour-step badges (`1차`, `2차`, ...).
- **Official SCA Flavor Wheel v2**: rebuilt the sunburst SVG wheel to match [SCA_TasterWheel_English_8.5x11.pdf](https://atlanticspecialtycoffee.com/wp-content/uploads/SCA_TasterWheel_English_8.5x11.pdf) (clockwise order from `FLORAL`, direct Tier-2 leaves, per-leaf colors with luminance contrast, and outer radial labels).

## [0.2.1] - 2026-12-25

### Added
- **Dripper & filter shape compatibility** (`DripperShape`: `Cone`/`FlatBottom`/`Hybrid`, `FilterShape`: `Cone`/`FlatBottom`): optional selection in Equipment Management; selecting a typed dripper in Recipes (and Cupping Notes) dynamically filters compatible filters (`Cone` → `Cone`, `FlatBottom` → `FlatBottom`, `Hybrid` → `Cone` & `FlatBottom`).
- **Bean archiving & extended metadata**: optional roaster-provided `0.5`-step 5-sphere sensory ratings (`acidity`, `body`, `fermentation`, `0.5..=5.0`), recommended degassing date (`recommended_degassing_date`), elapsed days since roast (`D+N일`), finished/archive flag (`is_archived`), lossless clipboard-pasteable/original image storage (`image_data_url`, up to 30MB) with full-size lightbox viewer, product URL (`purchase_url`), detailed origin fields (`region`, `farm`, `washing_station`, `producer`, `altitude`), and separate `flavor_notes` vs `memo`. Default bean cards stay minimal and reveal `memo`, images, links, origin, and sensory spheres inside a native `<dialog>` via **`자세히 보기`**.
- **Recipe reference beverage yield** (`ref_yield_g`): optional target yield weight with derived yield ratio and `yield_diff_g` comparison inside Cupping Notes.
- **Custom UI-matched searchable `ComboBox`** replacing native `<datalist>` for grinder, dripper, and filter selection with exact width alignment, keyboard navigation, and inline create hint.
- **Light & dark app icons**: cropped squircle brand icons for both native Tauri bundles (`crates/cofestory-app/icons/`) and automatic light/dark switching in the UI sidebar and favicon.
- **SQLite migration `0003_v0_2_1_extensions.sql`**.

### Changed
- **Streamlined Cupping Notes**: require selecting an active (non-archived) saved bean and remove duplicate manual bean inputs, remove the `"실제"` prefix from labels/metrics, group grinder + grind setting + micron together, accept total brew time in `분:초` (`MM:SS`), switch overall/taste scores to direct numeric inputs (removing sliders), and remove the embedded flavor wheel picker button/modal (Flavor Wheel remains in its dedicated tab).
- **Recipes**: added EK43 / Comandante C40 reference guidance under grind settings.
- **Design System**: unified styling for custom checkboxes (`appearance: none` + SVG mask), branded `<select>` (`appearance: base-select` with native fallback), `<input type="date">`, and symmetric 2-/3-column form grids.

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
