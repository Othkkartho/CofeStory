# CofeStory 소프트웨어 설계서 (SW Design Document)

## 1. 프로젝트 개요

### 1.1 목적

**CofeStory**는 홈브루잉(핸드드립) 커피 애호가가 자신만의 고정 레시피를 체계적으로 관리하고, 추출 시 변동 변수(분쇄도, 물 온도 등)와 실제 추출량 오차를 기록하여 커핑 노트(Cupping Note)를 통해 최적의 레시피를 찾아가는 크로스 플랫폼 애플리케이션입니다.

### 1.2 핵심 요구사항

1. **Rust 기반 풀스택 아키텍처**: 코어 로직, 스토리지, 웹 서버, UI까지 Rust 생태계 중심으로 구성하여 성능과 타입 안정성을 확보합니다.
2. **듀얼 실행 모드 지원**:
   * **스탠드얼론 앱 모드**: 로컬 디바이스(데스크톱/모바일)에서 독립적으로 실행.
   * **셀프호스팅 웹 서버 모드**: NAS(Synology, QNAP 등)나 홈 서버에 Docker/바이너리 형태로 띄워 웹 브라우저로 접속.
3. **유연한 데이터 저장소**: 로컬 스토리지뿐만 아니라 개인 클라우드(Google Drive, OneDrive, Dropbox 등) 연동을 통한 데이터 백업 및 동기화 지원.
4. **멀티 플랫폼 지원**:
   * Desktop: macOS (Universal Binary: Apple Silicon + Intel), Windows (`x86_64`)
   * Mobile: Android, iOS
   * Server: Linux (`x86_64`, `aarch64` - Docker 지원)

---

## 2. 시스템 아키텍처

### 2.1 Cargo Workspace 구조

단일 코드베이스에서 앱과 웹 서버를 모두 빌드할 수 있도록 **Rust Cargo Workspace** 기반의 모듈형 아키텍처를 채택합니다.

```text
CofeStoryProject/
├── Cargo.toml                 # Workspace 정의
├── GEMINI.md                  # AI 개발 어시스턴트 가이드
├── docs/
│   └── SW_DESIGN.md           # 본 설계서
├── crates/
│   ├── cofestory-core/        # 도메인 모델, 비율/오차 계산 로직, Trait 정의
│   ├── cofestory-storage/     # SQLite(로컬) & 클라우드 스토리지(OpenDAL/OAuth2) 어댑터
│   ├── cofestory-ui/          # 공통 프론트엔드 UI (Leptos / Dioxus -> WASM)
│   ├── cofestory-server/      # NAS/웹 배포용 HTTP 서버 (Axum + 정적 WASM 서빙)
│   └── cofestory-app/         # Tauri v2 기반 데스크톱/모바일 네이티브 앱 래퍼
└── docker/
    └── Dockerfile             # NAS 배포용 멀티아키텍처 컨테이너 이미지
```

### 2.2 실행 모드별 동작 방식

공통 UI(`cofestory-ui`)는 데이터 통신을 추상화된 `ApiClient` 트레이트로 처리합니다.

1. **스탠드얼론 앱 모드 (Tauri v2)**
   * UI(WebView 내 WASM) $\rightarrow$ **Tauri IPC (`invoke`)** $\rightarrow$ `cofestory-core` & `cofestory-storage` 직접 호출.
   * 필요시 설정에서 원격 NAS 서버 주소를 입력해 클라이언트 모드로 전환 가능.
2. **NAS / 웹 서버 모드 (Axum)**
   * 웹 브라우저(WASM) $\rightarrow$ **HTTP REST API (JSON)** $\rightarrow$ `cofestory-server` (Axum) $\rightarrow$ `cofestory-core` & `cofestory-storage`.
   * `cofestory-server`는 빌드된 `cofestory-ui`의 정적 파일(HTML/JS/WASM)을 바이너리에 임베딩(`rust-embed`)하여 단일 실행 파일 또는 경량 Docker 이미지로 배포.

---

## 3. 도메인 모델 및 데이터 설계

### 3.1 레시피 (`Recipe`) - 고정 변수

추출의 기준이 되는 고정 레시피 정보입니다.

| 필드명 | 타입 | 설명 | 비고 |
| :--- | :--- | :--- | :--- |
| `id` | `Uuid` | 레시피 고유 식별자 | PK |
| `name` | `String` | 레시피명 (예: V60 4:6 20g) | 필수 |
| `grinder` | `String` | 그라인더 모델명 | 고정 변수 |
| `dripper` | `String` | 드리퍼 모델명 | 고정 변수 |
| `ref_coffee_g` | `f64` | 기준 커피 양 (g) | 고정 변수 |
| `pours` | `Vec<PourStep>` | 차수별 물량 및 간격 리스트 | 1\~N차 유연 지원 |
| `memo` | `Option<String>` | 레시피 메모 | 선택 |
| `created_at` | `DateTime<Utc>` | 생성 일시 | 동기화 기준 |
| `updated_at` | `DateTime<Utc>` | 수정 일시 | 동기화 기준 |
| `is_deleted` | `bool` | 소프트 삭제 여부 | 클라우드 동기화용 |

**`PourStep` 구조체:**

* `step_order: u8` (차수: 1, 2, 3...)
* `water_g: f64` (해당 차수에 붓는 물의 양, g)
* `interval_sec: u32` (이전 차수와의 시간 간격 또는 대기 시간, 초)

**자동 계산 파생 필드 (Core 로직):**

* `ref_total_water_g`: $\sum \text{pours.water\_g}$
* `ref_ratio`: `1 : (ref_total_water_g / ref_coffee_g)`
* `pour_summary`: 예) `4차 | 물: 45-60-60-75g | 간격: 45-45-45초`

### 3.2 커핑 노트 (`CuppingNote`) - 변동 변수 및 평가

특정 레시피를 선택하여 실제 추출한 기록과 맛 평가 데이터입니다.

| 필드명 | 타입 | 설명 | 비고 |
| :--- | :--- | :--- | :--- |
| `id` | `Uuid` | 노트 고유 식별자 | PK |
| `recipe_id` | `Uuid` | 참조하는 고정 레시피 ID | FK (`Recipe.id`) |
| `brewed_at` | `DateTime<Utc>` | 추출 일시 |  |
| `bean_name` | `String` | 원두명 |  |
| `roastery` | `Option<String>` | 로스터리 |  |
| `roast_level` | `RoastLevel` | 배전도 (Enum: Light, MediumLight, Medium, MediumDark, Dark) |  |
| `grinder_setting` | `String` | **그라인더 단계** (예: "24 클릭", "4.5") | **변동 변수** |
| `water_temp_c` | `f64` | **물 온도 (°C)** | **변동 변수** |
| `total_time_sec` | `Option<u32>` | 총 추출 시간 (초) |  |
| `actual_coffee_g` | `f64` | 실제 사용된 커피 양 (g) | 오차 계산용 |
| `actual_water_g` | `f64` | 실제 부은 총 물량 (g) | 오차 계산용 |
| `scores` | `CuppingScores` | 항목별 점수 (1\~5점) | 향, 산미, 단맛, 쓴맛, 바디, 밸런스, 종합 |
| `tasting_notes` | `Option<String>` | 향미 노트 |  |
| `next_adjustment` | `Option<String>` | 다음 추출 시 조절할 메모 |  |
| `updated_at` | `DateTime<Utc>` | 수정 일시 | 동기화 기준 |

**자동 계산 파생 필드 (Core 로직):**

* `coffee_diff_g`: `actual_coffee_g - recipe.ref_coffee_g`
* `water_diff_g`: `actual_water_g - recipe.ref_total_water_g`
* `actual_ratio`: `1 : (actual_water_g / actual_coffee_g)`

---

## 4. 스토리지 및 클라우드 동기화 설계

### 4.1 Local-First 아키텍처

오프라인 환경(모바일, 데스크톱)에서도 즉각적인 응답성을 보장하기 위해 **Local-First** 방식을 채택합니다.

* **로컬 저장소**: `SQLite` (`sqlx` 또는 `rusqlite`)를 기본 DB로 사용.
* **클라우드 동기화**: **Apache OpenDAL** (`opendal` 크레이트)을 활용하여 다양한 스토리지 백엔드를 단일 인터페이스로 추상화합니다.
  * 지원 대상: Local FS, Google Drive, OneDrive, Dropbox, WebDAV (NAS 연동용).

### 4.2 동기화 전략

* **데이터 직렬화**: 동기화 시 레시피와 커핑 노드를 변경 단위(JSON 또는 SQLite 스냅샷/변경 로그)로 직렬화하여 클라우드의 지정된 폴더(`/CofeStoryData/`)에 업로드.
* **충돌 해결 (Conflict Resolution)**: 레코드별 `updated_at` 타임스탬프 기반의 **LWW (Last-Write-Wins)** 전략을 기본으로 하며, 삭제는 `is_deleted` 플래그(Tombstone)를 사용해 동기화 누락을 방지합니다.
* **인증 (OAuth2)**: 데스크톱/모바일은 시스템 브라우저 + Custom URI Scheme(Deep Link)을 통한 PKCE OAuth2 인증을 사용하고, 토큰은 OS 보안 저장소(Keychain, Windows Credential Manager, Android Keystore)에 암호화 저장합니다.

---

## 5. 빌드 및 배포 전략 (CI/CD)

GitHub Actions를 활용하여 릴리스 태그 푸시 시 모든 타겟 플랫폼 빌드를 자동화합니다.

| 타겟 플랫폼 | 빌드 도구 / 타겟 트리플 | 산출물 |
| :--- | :--- | :--- |
| **macOS** | `cargo tauri build --target universal-apple-darwin` | `.dmg`, `.app` (Universal Binary) |
| **Windows** | `cargo tauri build --target x86_64-pc-windows-msvc` | `.msi`, `.exe` |
| **Android** | `cargo tauri android build` | `.apk`, `.aab` |
| **iOS** | `cargo tauri ios build` | `.ipa` (macOS 러너 필요) |
| **NAS / Web** | `docker buildx` (`linux/amd64`, `linux/arm64`) | Docker Image (GHCR / Docker Hub) |

---

## 6. 주요 기술 스택 요약

* **언어**: Rust (2024 Edition 권장)
* **데스크톱/모바일 프레임워크**: Tauri v2
* **프론트엔드 UI**: Leptos 또는 Dioxus (Rust WASM) + Tailwind CSS
* **웹 서버**: Axum + Tokio
* **로컬 DB**: SQLite (`sqlx`)
* **클라우드 스토리지 추상화**: Apache OpenDAL (`opendal`)
* **직렬화**: `serde`, `serde_json`