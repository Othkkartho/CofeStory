# CofeStory

핸드드립 레시피부터 한 잔의 기록까지 관리하는 홈브루잉 앱입니다. 내 PC나 NAS에서 서버를 실행하고 브라우저로 접속하면 됩니다. 데이터는 내 기기에 저장됩니다.

## 주요 기능

- **레시피 · 타이머 · 브루잉 노트**: 차수별 푸어와 스위치를 안내하는 2트랙 타이머, TDS/EY 수율 자동 계산
- **레시피 검색 · 필터**: 여러 단어와 초성(`ㅋㄹㄹㅁㅌ`) 검색, 드리퍼 · 드리퍼 종류 필터
- **원두 `#번호` 아카이빙**: 등록하면 `#1`, `#2`가 자동으로 붙고, 삭제해도 재사용하지 않음. 원두 선택 목록은 최신 번호순
- **그라인더 캘리브레이션**: 소수점 클릭 ↔ 마이크론 양방향 변환
- **실시간 자동 갱신**: 다른 기기나 AI가 바꾼 내용을 새로고침 없이 반영
- **홈 화면**: PC와 모바일 모두 등록 현황과 바로가기가 있는 홈에서 시작, 모바일은 하단 5개 탭 제공
- **클라우드 동기화**: Google Drive, WebDAV, OneDrive, Dropbox, 로컬 폴더
- **AI / MCP 연동**: 앱 내 AI 어시스턴트, Claude Desktop 등 MCP 클라이언트 연결

## 빠른 시작

### 1. 서버 실행

[최신 릴리즈](https://github.com/Othkkartho/CofeStory/releases/latest)에서 파일을 받아 압축을 풀고, 그 폴더에서 실행합니다.

| 운영체제 | 파일 | 실행 |
| :--- | :--- | :--- |
| Windows | `cofestory-server-windows-x86_64.zip` | `.\cofestory-server.exe --open` |
| macOS | `cofestory-server-macos-universal.tar.gz` | `./cofestory-server --open` |
| Linux (x86_64) | `cofestory-server-linux-x86_64.tar.gz` | `./cofestory-server --open` |

macOS에서 보안 경고가 나오면 먼저 `xattr -d com.apple.quarantine cofestory-server`를 실행하세요.

**Docker (NAS · 홈 서버)**

```bash
git clone https://github.com/Othkkartho/CofeStory.git
cd CofeStory
cp docker/.env.example docker/.env
docker compose -f docker/docker-compose.yml up --build -d
```

### 2. 브라우저 접속

- 같은 컴퓨터: <http://localhost:3000> (`--open`을 붙이면 자동으로 열립니다)
- 스마트폰: 같은 Wi-Fi에서 `http://<PC 또는 NAS의 IP>:3000`

> 웹 화면에는 로그인 기능이 없으므로 인터넷에 직접 공개하지 말고 내부망에서 사용하세요.

포트 변경, 데이터 위치, 클라우드 동기화 설정은 [사용 매뉴얼](docs/USER_MANUAL.md)을 참고하세요.

## 문서

- [사용 매뉴얼](docs/USER_MANUAL.md): 설치, 기능별 사용법, FAQ
- [소프트웨어 설계서](docs/SW_DESIGN.md): 아키텍처, 데이터 모델, API
- [변경 이력](CHANGELOG.md) · [기여 가이드](CONTRIBUTING.md)

## 개발자용

100% Rust(Edition 2024) 워크스페이스입니다.

| 크레이트 | 역할 |
| :--- | :--- |
| `crates/cofestory-core` | 도메인 모델과 계산 로직 |
| `crates/cofestory-storage` | SQLite(`sqlx`), 클라우드 동기화(`opendal`), AI/MCP |
| `crates/cofestory-ui` | Leptos CSR(WASM) 프론트엔드 |
| `crates/cofestory-server` | Axum 서버, UI 내장(`rust-embed`) |
| `crates/cofestory-app` | Tauri v2 데스크톱 앱 (릴리즈 미포함, 소스 빌드용) |

소스에서 실행하려면 UI를 먼저 빌드합니다.

```bash
rustup target add wasm32-unknown-unknown
cargo install trunk --locked

cd crates/cofestory-ui
trunk build --release --no-default-features --features web
cd ../..
cargo run --release -p cofestory-server -- --open
```

검증 명령:

```bash
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
```

## 라이선스

[MIT License](LICENSE)
