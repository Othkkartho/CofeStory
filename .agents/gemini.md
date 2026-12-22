# GEMINI.md - CofeStoryProject

이 문서는 AI 코딩 어시스턴트(Gemini 등)가 **CofeStory** 프로젝트의 컨텍스트, 아키텍처, 코딩 컨벤션을 정확히 이해하고 일관된 코드를 작성할 수 있도록 돕는 가이드입니다.

## 1. 프로젝트 개요

* **프로젝트명**: CofeStory
* **목적**: 홈브루잉(드립 커피) 고정 레시피 관리 및 변동 변수(분쇄도, 물 온도 등) 기록을 위한 크로스 플랫폼 커핑 노트 앱.
* **핵심 특징**:
  * **100% Rust 기반** Workspace 구조.
  * **듀얼 모드**: Tauri v2 기반 네이티브 앱(macOS Universal, Windows x86_64, Android, iOS) + Axum 기반 셀프호스팅 웹 서버(NAS/Docker).
  * **스토리지**: Local SQLite 우선(Local-First) + 개인 클라우드(Google Drive, OneDrive, Dropbox 등) 동기화.

## 2. 워크스페이스 구조 및 역할

코드를 작성하거나 수정할 때 반드시 아래 크레이트 경계를 준수하세요.

* `crates/cofestory-core`:
  * 순수 Rust 도메인 모델(`Recipe`, `PourStep`, `CuppingNote`, `CuppingScores`) 및 비즈니스 로직(비율 계산, 오차 계산, 추출 요약 문자열 생성).
  * **규칙**: 플랫폼 종속적 코드(Tauri, Axum, WASM 전용 API 등)를 절대 포함하지 마세요. 모든 타겟(Native, Server, WASM)에서 컴파일되어야 합니다.
* `crates/cofestory-storage`:
  * `StorageRepository` 트레이트 구현.
  * 로컬 SQLite(`sqlx`) 및 클라우드 동기화(`opendal`) 담당.
* `crates/cofestory-ui`:
  * Rust WASM 기반 프론트엔드(Leptos/Dioxus).
  * 데이터 통신은 `ApiClient` 트레이트를 통해 추상화하여, 앱 모드(Tauri IPC)와 웹 모드(HTTP Fetch)를 컴파일 타임 피처 플래그(`#[cfg(feature = "tauri")]` / `#[cfg(feature = "web")]`)로 분기합니다.
* `crates/cofestory-server`:
  * Axum 기반 REST API 서버. `cofestory-ui` 빌드 산출물을 정적 서빙합니다.
* `crates/cofestory-app`:
  * Tauri v2 설정 및 네이티브 커맨드 바인딩.

## 3. 도메인 규칙 (Domain Rules)

1. **고정 변수 vs 변동 변수 구분**:
   * `Recipe`는 그라인더, 드리퍼, 기준 커피 양, 차수별 물량, 차수간 시간 간격을 고정값으로 가집니다.
   * `CuppingNote`는 `recipe_id`로 레시피를 참조하며, 매 추출마다 달라지는 `grinder_setting`, `water_temp_c`, `actual_coffee_g`, `actual_water_g`를 기록합니다.
2. **자동 계산 값**:
   * 기준 총 물량, 기준 비율, 실제 비율, 커피 양 오차(`actual - ref`), 물량 오차(`actual - ref`)는 DB에 중복 저장하지 않고 `cofestory-core`의 메서드로 동적 계산하는 것을 원칙으로 합니다.
3. **소프트 삭제**:
   * 클라우드 동기화 충돌 방지를 위해 레코드 삭제 시 물리 삭제 대신 `is_deleted = true`와 `updated_at` 갱신을 사용합니다.

## 4. 코딩 컨벤션 및 품질 기준

* **에러 핸들링**:
  * 라이브러리 크레이트(`core`, `storage`)에서는 `thiserror`를 사용해 명확한 에러 타입을 정의하세요.
  * 바이너리 크레이트(`server`, `app`)에서는 `anyhow` 또는 적절한 HTTP/IPC 에러 응답으로 변환하세요.
  * 프로덕션 코드에서 `.unwrap()` 및 `.expect()` 사용을 금지합니다(테스트 코드 제외).
* **비동기 처리**: `tokio` 런타임을 표준으로 사용합니다.
* **포맷팅 및 린트**: 모든 커밋 전 아래 명령어가 경고 없이 통과해야 합니다.

  ```bash
  cargo fmt --all -- --check
  cargo clippy --workspace --all-targets -- -D warnings
  cargo test --workspace
  ```

## 5. 주요 개발 명령어 (예정)

* **웹 서버(NAS) 로컬 실행**: `cargo run -p cofestory-server`
* **데스크톱 앱 개발 실행**: `cargo tauri dev`
* **macOS Universal 빌드**: `cargo tauri build --target universal-apple-darwin`
* **Docker 이미지 빌드**: `docker build -f docker/Dockerfile -t cofestory-server .`

## 6. AI 어시스턴트 작업 지침

* 새로운 기능을 추가할 때는 항상 `cofestory-core`의 도메인 모델과 단위 테스트를 먼저 작성하세요.
* UI 변경 시 데스크톱, 모바일(반응형), 웹 브라우저 환경 모두에서 정상 동작하는지 고려하세요.
* 설계 변경이 필요한 경우 `docs/SW_DESIGN.md`를 함께 업데이트하세요.