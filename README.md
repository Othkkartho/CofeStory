# CofeStory

100% Rust 기반의 크로스 플랫폼 홈브루잉(핸드드립) 고정 레시피 및 커핑 노트 애플리케이션입니다.

- **Local-First + 클라우드 동기화**: SQLite(`sqlx`) 로컬 저장소와 Apache OpenDAL 기반 동기화(`LocalFs`, `WebDAV`, `GoogleDrive`, `OneDrive`, `Dropbox`) 및 LWW(Last-Write-Wins) 병합 지원.
- **듀얼 실행 모드**:
  - **웹 서버 모드 (`cofestory-server`)**: Axum REST API + `rust-embed` 정적 WASM 서빙으로 NAS/Docker 환경에 단일 컨테이너 배포.
  - **네이티브 앱 모드 (`cofestory-app`)**: Tauri v2 데스크톱/모바일 앱. 설정에서 원격 NAS 서버 URL로 런타임 전환 가능.
- **공통 UI (`cofestory-ui`)**: Leptos CSR (Rust WASM) + Trunk + 라이트/다크 자동 대응 Modern CSS.

자세한 아키텍처와 데이터 모델은 [docs/SW_DESIGN.md](docs/SW_DESIGN.md)를 참고하세요.

## Workspace 구성

| 크레이트 | 역할 |
| :--- | :--- |
| `crates/cofestory-core` | 순수 Rust 도메인 모델(`Recipe`, `CuppingNote`, `CuppingScores`), 비율/오차 계산, 브루잉 스케줄, LWW 병합 |
| `crates/cofestory-storage` | `StorageRepository` 트레이트, SQLite(`sqlx`) 구현, `CloudSyncService`(`opendal`) |
| `crates/cofestory-ui` | Leptos CSR WASM UI (레시피, 브루잉 타이머, 커핑 노트 + 레이더 차트, 설정/동기화) |
| `crates/cofestory-server` | Axum REST API 서버 및 임베디드 정적 파일 서빙 |
| `crates/cofestory-app` | Tauri v2 네이티브 앱 래퍼 및 IPC 커맨드 |

## 빠른 시작

### 1. 사전 준비

```bash
rustup target add wasm32-unknown-unknown
# Trunk 설치 (또는 GitHub Releases 바이너리 사용)
cargo install trunk --locked
```

### 2. UI(WASM) 빌드 및 웹 서버 실행

```bash
cd crates/cofestory-ui
trunk build --release
cd ../..

cargo run -p cofestory-server
```

브라우저에서 `http://localhost:3000`으로 접속합니다.

환경 변수:
- `COFESTORY_BIND` (기본값: `0.0.0.0:3000`)
- `COFESTORY_DB_PATH` (기본값: `./data/cofestory.db`)
- `COFESTORY_SERVER_MODE` (기본값: `web`)
  - `web`: 웹 UI + REST API 서버 (브라우저 접속과 앱 원격 연결 모두 지원)
  - `api` (별칭: `app`, `api_only`, `api-only`, `headless`): 앱 전용 API 서버 (웹 UI 비활성화, 네이티브 앱의 원격 서버로만 운용)

### 3. Docker (Linux / NAS 셀프호스팅)

```bash
cp docker/.env.example docker/.env
# 필요 시 docker/.env에서 COFESTORY_SERVER_MODE=api (또는 app)로 변경
docker compose -f docker/docker-compose.yml up --build -d
```

> `COFESTORY_SERVER_MODE=api`로 띄운 경우 브라우저에서 `/` 접속 시 웹 UI 대신 안내 JSON(`404`)이 반환되며, 데스크톱/모바일 앱의 **설정 → 실행 모드 / 원격 NAS 서버**에 서버 주소를 입력해 연결합니다.

### 4. 검증 명령어

```bash
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
cargo check -p cofestory-core --target wasm32-unknown-unknown
cargo check -p cofestory-ui --target wasm32-unknown-unknown --no-default-features --features web
cargo check -p cofestory-ui --target wasm32-unknown-unknown --no-default-features --features tauri
```

## 라이선스

[MIT License](LICENSE)
