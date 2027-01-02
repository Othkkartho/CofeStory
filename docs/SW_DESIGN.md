# CofeStory 소프트웨어 설계서 (SW Design Document)

## 1. 프로젝트 개요

### 1.1 목적

**CofeStory**는 홈브루잉(핸드드립) 커피 애호가가 자신만의 고정 레시피를 체계적으로 관리하고, 추출 시 변동 변수(분쇄도, 물 온도 등)와 실제 추출량 오차를 기록하여 커핑 노트(Cupping Note)를 통해 최적의 레시피를 찾아가는 크로스 플랫폼 애플리케이션입니다.

### 1.2 핵심 요구사항

1. **100% Rust 기반 풀스택 아키텍처**: 코어 로직, 스토리지, 웹 서버, UI까지 Rust 생태계 중심으로 구성하여 성능과 타입 안정성을 확보합니다.
2. **서버 실행 → 브라우저 접속을 기본 사용 방식으로 제공**:
   * **셀프호스팅 웹 서버 (기본)**: Windows / macOS / Linux 단일 실행 파일 또는 Docker로 `cofestory-server`를 띄우고 PC·모바일 브라우저로 접속. `--open` 플래그(또는 `COFESTORY_OPEN_BROWSER=true`)로 기본 브라우저를 자동 실행.
   * **네이티브 앱**: Tauri v2 데스크톱 앱으로 로컬에서 독립 실행 (v0.4.5부터 릴리즈에 포함하지 않으며 소스에서 빌드).
3. **유연한 데이터 저장소**: 로컬 SQLite(Local-First)뿐만 아니라 Apache OpenDAL 기반 양방향 LWW 동기화(Google Drive, OneDrive, Dropbox, Local FS, WebDAV)를 지원.
   * **동기화 시점**: `수동(Manual)` / `데이터 저장 시(OnSave)` / `앱 종료 시(OnExit)` 선택 가능 (`sync_settings` 테이블, 클라우드 스냅샷 비포함).
   * **할당량 보호(Quota Guard)**: HTTP `403`(할당량 초과) 또는 `429`(Too Many Requests) 발생 시 당일 동기화를 자동 중지하며, 사용자가 비용 발생 경고에 명시적으로 동의할 때만 당일 동기화를 다시 활성화합니다.
   * **개인 클라우드 연결 방식 (v0.5.0)**: Google Drive, OneDrive, Dropbox는 `동기화 폴더 지정`(권장, 데스크톱 클라이언트가 업로드)과 `API 키 연결` 중에서 선택합니다. API 키와 WebDAV 비밀번호는 SQLite에 저장하지 않고 보안 저장소(Windows Credential Manager / macOS Keychain / Linux AES-256-GCM 암호화 볼트 `0600`)에만 저장합니다.
4. **멀티 플랫폼 지원**:
   * Desktop: macOS (Universal Binary: Apple Silicon + Intel), Windows (`x86_64`)
   * Mobile: Android, iOS
   * Server: Windows (`x86_64`), macOS (Universal Binary), Linux (`x86_64` static musl), Docker

---

## 2. 시스템 아키텍처

### 2.1 Cargo Workspace 구조

단일 코드베이스에서 앱과 웹 서버를 모두 빌드할 수 있도록 **Rust Cargo Workspace** 기반의 모듈형 아키텍처를 채택합니다.

```text
CofeStoryProject/
├── Cargo.toml                 # Workspace 정의
├── .agents/GEMINI.md          # AI 개발 어시스턴트 가이드
├── .github/
│   ├── ISSUE_TEMPLATE/        # 버그 리포트/기능 요청 템플릿
│   ├── pull_request_template.md
│   └── workflows/             # CI & Release 워크플로우
├── docs/
│   ├── SW_DESIGN.md           # 본 설계서
│   └── USER_MANUAL.md         # 사용자 매뉴얼
├── crates/
│   ├── cofestory-core/        # 도메인 모델, 비율/오차 계산, 브루잉 스케줄, LWW 병합 로직
│   ├── cofestory-storage/     # SQLite(sqlx) & 클라우드 동기화(OpenDAL) 어댑터
│   ├── cofestory-ui/          # 공통 프론트엔드 UI (Leptos CSR -> WASM + Trunk)
│   ├── cofestory-server/      # NAS/웹 배포용 HTTP 서버 (Axum + rust-embed WASM 서빙)
│   └── cofestory-app/         # Tauri v2 기반 데스크톱/모바일 네이티브 앱 래퍼
└── docker/
    ├── Dockerfile             # NAS 배포용 멀티스테이지 컨테이너 이미지
    └── docker-compose.yml     # NAS 배포 예시 Compose 설정
```

### 2.2 실행 모드별 동작 방식 및 `ApiClient`

공통 UI(`cofestory-ui`)는 데이터 통신을 `ApiClient` 추상화로 처리하며, 컴파일 타임 피처 플래그(`web` / `tauri`)로 기본 백엔드를 결정합니다.

1. **웹 서버 모드 (`--features web`, 기본값)**
   * 웹 브라우저(WASM) → `HttpApiClient` (상대 경로 `/api/*` Fetch) → `cofestory-server` (Axum) → `cofestory-core` & `cofestory-storage`.
   * `cofestory-server`는 빌드된 `cofestory-ui/dist` 정적 파일(HTML/JS/WASM/CSS)을 `rust-embed`로 바이너리에 임베딩하여 단일 실행 파일 또는 경량 Docker 이미지로 배포합니다.
2. **스탠드얼론 앱 모드 (`--features tauri`)**
   * UI(WebView 내 WASM) → `TauriApiClient` (`window.__TAURI_INTERNALS__.invoke`) → `cofestory-app` IPC 커맨드 → `cofestory-core` & `cofestory-storage`.
   * v0.4.4에서 설정 화면의 실행 모드·원격 서버 URL 입력 UI를 제거했습니다. 이전 버전에서 저장한 `localStorage["cofestory-remote-url"]`은 네이티브 앱에서만 하위 호환으로 읽으며, 웹 빌드는 이 값을 무시하고 항상 자신을 서빙한 서버(same-origin)와 통신합니다.

---

## 3. 도메인 모델 및 데이터 설계

### 3.1 레시피 (`Recipe`) - 고정 변수

추출의 기준이 되는 고정 레시피 정보입니다.

| 필드명 | 타입 | 설명 | 비고 |
| :--- | :--- | :--- | :--- |
| `id` | `Uuid` | 레시피 고유 식별자 | PK |
| `name` | `String` | 레시피명 (예: V60 4:6 20g) | 필수 |
| `grinder` | `Option<String>` | 그라인더 모델명 | 선택 (기물 선택 또는 임의 입력, 자동 등록 안 함) |
| `dripper` | `String` | 드리퍼 모델명 | 필수 (기물 선택 또는 임의 입력, 자동 등록 안 함) |
| `filter` | `Option<String>` | 필터명 | 선택 (기물 선택 또는 임의 입력, 자동 등록 안 함) |
| `brew_style` | `BrewStyle` | 추출 방식 (`hot` / `iced`) | 기본 `hot` |
| `recipe_category` | `RecipeCategory` | 레시피 분류 (`filter` / `variation`) | 기본 `filter`, 재료가 있으면 `variation`으로 정규화 |
| `additives` | `Vec<RecipeAdditive>` | 바리에이션 재료 목록 | 기본 빈 목록, SQLite JSON 컬럼 |
| `ice_g` | `Option<f64>` | 얼음 양 (g, 아이스 레시피 전용) | 선택, `> 0` (`hot`일 때 `None` 정규화) |
| `is_switch_dripper` | `bool` | 스위치/침출식 밸브 드리퍼 여부 | 기본 `false` |
| `grind` | `GrindSpec` | 분쇄도 최소/최대 및 마이크론(µm) 최소/최대 | 선택 |
| `water_temp_min_c` / `max_c` | `Option<f64>` | 물 온도 범위 (°C) | 선택, `0..=100` |
| `ref_coffee_g` | `f64` | 기준 커피 양 (g) | 고정 변수, `> 0` |
| `ref_yield_g` / `ref_yield_max_g` | `Option<f64>` | 기준 최종 추출량 범위 (g, UI 정수 입력 `최소 ~ 최대`) | 선택, `> 0`, `min <= max` (범위 내 오차 `0.0g`) |
| `total_time_min_sec` / `total_time_max_sec` | `Option<u32>` | 총 추출 시간 (초, UI `단일 분:초` / `범위 최소~최대`) | 선택, `> 0`, `min <= max` |
| `pours` | `Vec<PourStep>` | 차수별 물량·간격·교반·스위치·구간온도 리스트 | 1~N차 유연 지원, 최소 1개 |
| `memo` | `Option<String>` | 레시피 메모 | 선택 |
| `created_at` | `DateTime<Utc>` | 생성 일시 | 동기화 기준 |
| `updated_at` | `DateTime<Utc>` | 수정 일시 | 동기화 기준 |
| `is_deleted` | `bool` | 소프트 삭제 여부 | 클라우드 동기화용 Tombstone |

**`PourStep` 구조체:**

* `step_order: u8` (차수: 1부터 순차 증가)
* `water_g: f64` (해당 차수에 붓는 물의 양, g, `> 0`)
* `interval_sec: u32` (다음 차수 간격 / 마지막 차수 완료 대기 시간, 초)
  * **1~(N-1)차**: 해당 차수 시작 시점부터 **다음 차수** 시작까지 기다리는 시간(초)입니다.
  * **마지막 차수(N차)**: 마지막 푸어 후 **추출 완료**까지 기다리는 시간(초)입니다(`0` 또는 미입력 시 미지정).
  * **양방향 자동 계산 (`reconcile_timing_fields`)**:
    * 모든 차수의 간격(마지막 차수 `> 0`)이 입력되고 총 추출 시간이 비어 있으면 합계를 `total_time_min_sec`에 자동 반영합니다.
    * 총 추출 시간이 입력되고 마지막 차수 대기 시간이 비어 있으면(`0`), `target_total - sum(pours[..N-1])`로 자동 계산합니다.
* `agitate: bool` (교반 진행 여부, 기본 `false`) 및 `agitation_note: Option<String>`
* `switch_state: Option<SwitchState>` (`open` / `closed`) 및 `switch_open_after_sec: Option<u32>`
* `water_temp_c: Option<f64>` (특정 구간 물 온도 변경, 선택)

**`RecipeAdditive` 구조체 (v0.5.0, `0015_v0_5_0_recipe_variations.sql`):**

* `name: String` (필수), `amount: f64` (`> 0`), `unit: String` (기본 `g`, UI는 `g`/`ml`/`스푼`/`샷`/`개` 제공)
* `temp_c: Option<f64>` (`0..=100`), `note: Option<String>`
* `timing: AdditiveTiming` (`before_brew` 추출 전 서버/컵, `after_brew` 추출 후 완성, 기본 `after_brew`)
* 재료는 기준 물량·비율 계산에 포함하지 않습니다.

**자동 계산 파생 필드 (Core 로직, DB 비저장):**

* `ref_total_water_g`: $\sum \text{pours.water\_g}$
* `effective_ice_g` / `ref_total_liquid_g`: `iced`일 때 `ice_g`(미입력 시 `0.0`) 및 `ref_total_water_g + effective_ice_g`
* `ref_ratio`: `ref_total_liquid_g / ref_coffee_g` (표시 형식: `1 : 15.0`, 핫 레시피는 기존 `ref_total_water_g / ref_coffee_g`와 동일)
* `intervals_total_sec`: 마지막 차수 대기 시간이 `> 0`일 때 모든 `interval_sec`의 합
* `pour_summary`: 예) `4차 | 물: 45-60-60-75g | 간격: 45-45-45-45초` (1차 단일 추출·완료 대기 미지정 시 `간격: -`)
* `cumulative_water_schedule`: 브루잉 타이머용 차수별 시작 시각(`start_sec`), 다음 차수/완료 대기 시간(`interval_sec`), 차수 물량(`water_g`), 누적 목표 물량(`cumulative_water_g`) 리스트

### 3.2 커피 노트 (`CuppingNote`) - 변동 변수 및 평가

특정 레시피를 선택하여 실제 추출한 기록과 맛 평가 데이터입니다. (내부 구조체명은 하위 호환성을 위해 `CuppingNote`를 유지합니다.)

| 필드명 | 타입 | 설명 | 비고 |
| :--- | :--- | :--- | :--- |
| `id` | `Uuid` | 노트 고유 식별자 | PK |
| `recipe_id` | `Uuid` | 참조하는 고정 레시피 ID | FK (`recipes.id`) |
| `brewed_at` | `DateTime<Utc>` | 추출 일시 |  |
| `consumed_date` | `Option<String>` | **커피 섭취 일자** (`YYYY-MM-DD`) | 기본값: 등록 일자(`created_at`)와 동일 |
| `bean_name` | `String` | 제품 이름 (저장된 원두에서 불러옴) | 필수 |
| `roastery` | `Option<String>` | 로스터리 | 선택 |
| `roast_level` | `RoastLevel` | 배전도 (`Light`, `MediumLight`, `Medium`, `MediumDark`, `Dark`) |  |
| `grinder_setting` | `String` | **그라인더 단계** (예: "24 클릭", "4.5") | **변동 변수**, 필수 |
| `water_temp_c` | `f64` | **물 온도 (°C)** | **변동 변수**, `0.0..=100.0` |
| `total_time_sec` | `Option<u32>` | 총 추출 시간 (초) | 브루잉 타이머 연동 가능 |
| `actual_coffee_g` | `f64` | 사용된 커피 양 (g) | 오차 계산용, `> 0` |
| `actual_water_g` | `f64` | 부은 총 물량 (g) | 오차 계산용, `> 0` |
| `scores` | `CuppingScores` | 맛 평가 (`아로마`, `산미`, `단맛`, `쓴맛`, `바디감(무게감)` `1.0..=5.0`) + **종합 점수 (`0.0..=100.0`)** | 5축 레이더 차트 |
| `tasting_notes` | `Option<String>` | 향미 노트 (직접 기록, 플레이버 휠은 별도 참고 탭) | 선택 |
| `cupping_memo` | `Option<String>` | 커핑 메모 | 선택 |
| `actual_grinder` / `actual_filter` | `Option<String>` | 사용 그라인더 / 필터 | 선택 (자동 저장) |
| `actual_micron` | `Option<u32>` | 분쇄 입도 (µm) | 선택 |
| `actual_yield_g` | `Option<f64>` | 최종 추출량 / 커피 나온 양 (g) | 수율비 계산용 |
| `roast_date` / `bean_id` | `Option<String>` / `Option<Uuid>` | 로스팅 날짜(`YYYY-MM-DD`) / 저장 원두 참조 | 선택 |
| `created_at` | `DateTime<Utc>` | 생성 일시 | 동기화/감사 기준 |
| `updated_at` | `DateTime<Utc>` | 수정 일시 | 동기화 기준 |
| `is_deleted` | `bool` | 소프트 삭제 여부 | 클라우드 동기화용 Tombstone |

**`CuppingScores` 구조체:**

* `aroma` (아로마, 기본 `3.0`), `acidity` (산미), `sweetness` (단맛), `bitterness` (쓴맛), `body` (바디감/무게감, 기본 `3.0`): 각 `1.0..=5.0` (UI 0.5점 단위)
* `overall_score` (종합 점수): `0.0..=100.0` (100점 만점, 기본 `80.0`)
* 파생 계산: `taste_average()` (5개 항목 평균), `as_taste_axes()` (5축 오각형 레이더 차트용 좌표)

**자동 계산 파생 필드 (Core 로직, DB 비저장):**

* `effective_consumed_date()`: `consumed_date`가 있으면 해당 값, 없으면 `created_at` 기준 날짜(`YYYY-MM-DD`)
* `coffee_diff_g`: `actual_coffee_g - recipe.ref_coffee_g`
* `water_diff_g`: `actual_water_g - recipe.ref_total_water_g`
* `yield_diff_g`: `actual_yield_g - recipe.ref_yield_g` (둘 다 존재할 때 계산)
* `actual_ratio`: `actual_water_g / actual_coffee_g` (표시 형식: `1 : 15.0`)
* `yield_ratio`: `actual_yield_g / actual_coffee_g`

**목록 정렬 (`NoteSortBy`) 및 검색 (`NoteFilter`):**

* 기본 정렬: `ConsumedDateDesc` (**커피 섭취 일자 내림차순 → 등록 일시 내림차순**). 오름차순 및 점수/등록일 기준 사용자 지정 정렬 지원.
* 검색 필터: 제품 이름(`bean_q`), 로스터리(`roastery_q`), 향미 노트(`tasting_q`), 통합 검색(`q`), 기준 레시피(`recipe_id`), 배전도(`roast_level`), 커피 섭취 일자 범위(`consumed_from`~`consumed_to`), 등록 일자 범위(`created_from`~`created_to`).

### 3.3 기물(`EquipmentItem`), 원두(`Bean`) 및 로스팅 업체(`Roastery`) 관리

* **`EquipmentItem`**: `kind`(`grinder`, `dripper`, `filter`), `name`, `is_switch`(스위치 드리퍼 여부), `dripper_shape`(`cone` / `flat_bottom` / `hybrid`, 선택), `filter_shape`(`cone` / `flat_bottom`, 선택), `grinder_calibration`(그라인더 전용 선택 항목: `max_clicks` + 3개 `(click, micron)` 기준점, SQLite `grinder_calibration_json` 컬럼 `0013_v0_4_3_grinder_calibration.sql`), `memo`, `is_deleted`.
  * 그라인더 카드의 **`자세히 보기`** 모달은 정적 표 대신 슬라이더/숫자 입력 기반 **양방향 클릭 ↔ 마이크론 변환기**를 제공합니다. `GrinderClickCalibration`의 `max_clicks`와 기준점 `click`은 `0.1` 단위 `f64`이며(v0.4.4, 기존 정수 JSON과 호환), 3개 기준점 구간별 선형 보간/외삽으로 클릭→마이크론 및 마이크론→클릭(가장 가까운 `0.1` 클릭)을 계산합니다. 모달은 `닫기` 버튼으로만 닫히고, 캘리브레이션이 없으면 마이크론만 `—`로 표시하고 저장은 정상 동작합니다.
  * `BeanFieldConfig`·`RecipeFieldConfig` 기반 **`필드 편집`** 버튼은 메모를 제외한 각 선택 분류(`생두 · 산지 정보`, `로스팅 정보`, `원두 품질 지표` / `기물 · 물 추천`, `기본 추출 조건`, `차수별 추출 · 타임라인`) 하단에 개별 배치되어 해당 분류의 항목만 편집·기본값 복원할 수 있습니다. 메모 분류는 항상 표시되며, 숨김 처리한 필드는 값이 있어도 입력 폼·상세 모달에서 즉시 숨겨지고 기존 DB 값은 유지되어 다시 켜면 복원됩니다.
  * **AI 모델 조회 · Thinking Level · 첨부파일**: 앱 내 어시스턴트 설정에서 API 키 등록/저장 또는 `키로 모델 조회` 클릭 시 제공자별 모델 목록(`/api/ai/models`, Tauri `list_ai_models`)을 자동 조회해 검색형 `ComboBox`로 선택할 수 있으며, `유틸 → AI 어시스턴트` 상단의 통합 **모델 · Thinking Level 선택 팝오버**(검색, 새로고침, 제공자 아이콘, `›` Thinking 하위 메뉴)에서 대화 중 바로 전환할 수 있습니다. `Thinking Level`(`auto`/`off`/`low`/`medium`/`high`, 미지원 모델 자동 폴백)과 채팅 이미지·파일 첨부(최대 5개·15MB, 클립보드 붙여넣기 지원, 로컬 LLM 비전 미지원/바이너리 예외 안내 포함)를 지원합니다.
  * 브루잉 노트의 소수점 입력 필드(물 온도, 종합 점수, 기본 5항목 및 CoE 8항목 점수, 추출 변수)는 `DecimalInput`(`type="text" inputmode="decimal"`, `step_units` 지원)을 사용해 `.5` 등 소수점 직접 입력과 증감 버튼 조작을 모두 안정적으로 지원합니다.
  * 레시피·커피 노트 작성 시 입력한 새 기물명은 대소문자 구분 없이 중복을 피해 자동 등록됩니다.
  * 기물 관리에서 이름, 드리퍼 형태, 필터 형태로 검색/필터할 수 있습니다.
  * 드리퍼에 형태가 지정되어 있으면 필터 `ComboBox`에는 호환 필터만 표시됩니다(`cone` → `cone`, `flat_bottom` → `flat_bottom`, `hybrid` → `cone` & `flat_bottom`).
* **`Roastery`**: `id`, `name`, `created_at`, `updated_at`, `is_deleted`.
  * 별도의 로스팅 업체 관리 페이지 없이, 원두 등록/수정 시 입력한 업체명을 대소문자 구분 없이 자동 저장합니다. (기존 `beans.roastery` 값은 마이그레이션 후 자동 백필됩니다.)
  * `RoasteryComboBox` 드롭다운 내에서 검색, 인라인 이름 수정(연결된 활성 원두의 `roastery` 값도 함께 갱신), 인라인 소프트 삭제를 지원합니다.
* **`Bean`**: `name`(제품 이름), `roastery`, `roast_date`(`YYYY-MM-DD`), `roast_level`, `bean_type`(`single` / `blend`), `blend_components`(`Vec<BlendComponent>`, 블렌드 시 비율 합계 **100%** 검증), `flavor_notes`, `memo`, `recommended_degassing_date`(`YYYY-MM-DD`), `is_archived`(원두 소진/아카이빙), 로스터 지표 5단계 구 형태·0.5 단위(`acidity`, `body`, `fermentation`, `0.5..=5.0`), 세부 산지(`region`, `farm`, `washing_station`, `producer`, `altitude`), `image_data_url`(무압축 원본 클립보드 붙여넣기/파일, 최대 30MB, 클릭 시 원본 크기 라이트박스 확대), `purchase_url`, `is_deleted`.
  * 원두 관리에서 제품 이름, 로스팅 업체, 향미, 배전도, 원두 구분(싱글/블렌드), 로스팅 날짜 범위로 검색/필터할 수 있습니다.
  * 기본 카드에는 핵심 정보 + 로스팅 경과일(`D+N일`) + 향미 + `원두 소진` 토글만 표시하고, 블렌드 구성 비율·메모·이미지·링크·산지·로스터 지표는 **`자세히 보기`** 모달에서 확인합니다.
  * **원두 번호 아카이빙 (v0.4.4, `0014_v0_4_4_archive_and_revision.sql`)**: `archive_number: Option<u64>`는 등록 시 저장소가 한 번만 부여하는 영구 번호로, `#1 - 원두 이름` 형식(`Bean::display_name`)으로 표시합니다.
    * 번호는 `app_sequences` 테이블의 단조 증가 카운터(`bean_archive_number`)를 `BEGIN IMMEDIATE` 트랜잭션에서 할당하므로 동시 쓰기(`--mcp` 프로세스 포함)에도 중복되지 않고, 소프트 삭제 후에도 재사용하지 않습니다. 기존 원두는 마이그레이션 시 등록 순서대로 번호를 부여합니다.
    * 가져오기·동기화 시 카운터는 저장된 최대 번호 이후로만 전진하며, 번호가 없는 구버전 레코드는 로컬 번호를 유지합니다. 카운터는 DB별로 독립적이므로 서로 다른 DB에서 각각 등록한 원두를 동기화하면 번호가 겹칠 수 있습니다.
    * `UserPreferences.bean_archive_numbering`(기본 `true`)을 끄면 번호 표시를 숨기고 새 원두에 번호를 부여하지 않습니다.
    * UI 검색과 AI 도구(`list_beans`, `get_bean`)는 `#1`/`1` 및 `archive_number` 조회를 지원합니다.
  * 아카이빙된 원두는 커피 노트의 원두 선택 목록에서 자동으로 제외되며, 선택 드롭다운은 `#1 - 제품 이름 (로스터리)` 형식으로 표시합니다(번호 표시를 끄면 번호 생략).
  * **원두 선택 목록 정렬 (v0.4.5)**: 원두 선택 드롭다운은 `sort_beans_for_picker`로 `archive_number DESC` → `created_at DESC` 순으로 정렬하며, 번호가 없는 원두는 마지막에 표시합니다.
  * **템플릿 불러오기/복제**: 레시피와 원두 등록 화면에서 기존 항목을 불러와 수정할 부분만 변경한 뒤 새 항목으로 저장할 수 있습니다.

### 3.4 브루잉 타이머 (Brew Timer)

* 선택한 `Recipe`의 `cumulative_water_schedule()`을 기반으로 차수별 시작 시간과 누적 목표 물량을 실시간 안내합니다.
* 진행률(`<progress>`), 현재/다음 차수 하이라이트, 시작/일시정지/초기화 제어, **"이 추출로 커핑 노트 작성"** 액션(선택된 `recipe_id`와 측정된 `total_time_sec`, 기준 커피/물량 프리필)을 제공합니다.
* **바리에이션 재료 (v0.5.0)**: `before_brew` 재료는 상단 준비 칩과 차수별 가이드의 첫 항목으로, `after_brew` 재료는 가이드의 마지막 완성 항목으로 표시합니다.
* **타임라인 시각 눈금 (v0.5.0)**: `BrewTimerPlan::build_axis_layout(min_gap_pct)`가 시작, 푸어 완료, 차수 시작, 스위치 전환, 목표 시각을 `TimerAxisTick`으로 만들고 같은 시각의 이벤트는 하나로 합칩니다.
  * 라벨은 최대 3개 레인에 나눠 배치해 겹침을 피합니다. UI는 트랙 막대와 같은 열에 `pct` 위치로 눈금선을 그리고, 지난 눈금을 강조합니다.
  * 간격이 좁아 라벨이 겹칠 수 있으면 `recommended_min_width_px`에 트랙 라벨 열 너비를 더해 최소 너비로 적용하고, 좁은 화면에서는 가로로 스크롤합니다.

---

## 4. API 및 IPC 인터페이스

### 4.1 REST API (`cofestory-server`)

| 메서드 | 경로 | 설명 |
| :--- | :--- | :--- |
| `GET` | `/api/health` | 서버 상태 및 버전 조회 |
| `GET` | `/api/revision` | 현재 DB 리비전 조회 (`{"revision": N}`) |
| `GET` | `/api/events` | DB 리비전 변경 SSE 스트림 (`event: revision`) |
| `GET` | `/api/recipes` | 활성 레시피 목록 조회 (`is_deleted = false`) |
| `POST` | `/api/recipes` | 레시피 생성 (유효성 실패 시 `400`) |
| `GET` | `/api/recipes/{id}` | 레시피 단건 조회 |
| `PUT` | `/api/recipes/{id}` | 레시피 수정 |
| `DELETE` | `/api/recipes/{id}` | 레시피 소프트 삭제 |
| `GET` | `/api/notes` | 커피 노트 목록 조회 (`?recipe_id=&roast_level=&q=&bean_q=&roastery_q=&tasting_q=&consumed_from=&consumed_to=&created_from=&created_to=&sort_by=`) |
| `POST` | `/api/notes` | 커핑 노트 생성 |
| `GET` | `/api/notes/{id}` | 커핑 노트 단건 조회 |
| `PUT` | `/api/notes/{id}` | 커핑 노트 수정 |
| `DELETE` | `/api/notes/{id}` | 커핑 노트 소프트 삭제 |
| `GET` | `/api/roasteries` | 로스팅 업체 목록 조회 (`is_deleted = false`) |
| `POST` | `/api/roasteries` | 로스팅 업체 생성 (대소문자 무관 중복 재사용) |
| `PUT` | `/api/roasteries/{id}` | 로스팅 업체명 수정 (활성 원두 `roastery` 연동 갱신) |
| `DELETE` | `/api/roasteries/{id}` | 로스팅 업체 소프트 삭제 |
| `GET` | `/api/db/export` | 현재 DB 전체(레시피·노트·기물·원두·로스터리·Tombstone) JSON 내보내기 (`sync_settings` 제외) |
| `POST` | `/api/db/import` | JSON 백업 가져오기 (`merge` LWW 병합 / `replace` 트랜잭션 전체 덮어쓰기, 최대 `64 MiB`) |
| `GET` | `/api/sync/export` | 동기화 스냅샷(JSON, Tombstone 포함) 내보내기 |
| `POST` | `/api/sync/run` | 지정된 `CloudBackendConfig`로 OpenDAL 양방향 LWW 동기화 실행 |
| `POST` | `/api/sync/trigger` | 저장된 설정으로 동기화 실행 |
| `GET` | `/api/sync/overview` | 동기화 설정, 보안 저장소의 키 저장 여부, 할당량 상태 조회 (키 값은 반환하지 않음) |
| `PUT` | `/api/sync/settings` | 동기화 시점 및 저장소 설정 저장 (동기화는 실행하지 않음) |
| `GET` | `/api/sync/cloud-folders` | 서버가 실행 중인 컴퓨터에서 감지한 클라우드 동기화 폴더 조회 |
| `DELETE` | `/api/sync/secret?provider=` | 지정된 저장소의 API 키 또는 비밀번호 삭제 |
| `POST` | `/api/sync/quota/override` | 비용 경고 동의 후 당일 동기화 재개 |
| `GET` / `PUT` | `/api/ai/config` | AI 설정(활성 제공자, 모델, 로컬 LLM URL, `read_only`, 로컬 MCP 브리지, 런타임 메타데이터) 조회·수정 |
| `DELETE` | `/api/ai/key?provider=` | 지정된 AI 제공자의 보안 저장소 API 키 삭제 |
| `POST` / `DELETE` | `/api/ai/token/generate`, `/api/ai/token` | 원격 AI/MCP Bearer 토큰 발급(1회 반환) 및 삭제 |
| `POST` | `/api/ai/local-llm/probe` | 로컬 LLM(Ollama/LM Studio/OpenAI 호환) 연결 테스트 및 모델 목록 조회 |
| `POST` | `/api/ai/chat` | 앱 내 AI 어시스턴트 대화 실행 (도구 호출 포함) |
| `POST` / `GET` / `DELETE` | `/mcp` | Streamable HTTP MCP JSON-RPC 2.0 엔드포인트 (`localhost`·내부망 HTTP 허용, 공개 원격 접속은 HTTPS 필수, Bearer 인증, `2025-03-26`·`2024-11-05`) |
| `GET` | `/api/openapi.json` | OpenAPI 3.1.0 스펙 (ChatGPT Custom GPT Actions·외부 REST용, `/api/ai/v1/*` 대상) |
| `GET` / `POST` / `PUT` | `/api/ai/v1/{recipes,beans,equipment,notes,roasteries}` | AI 전용 REST API (`localhost`·내부망 HTTP 허용, 공개 원격 접속은 HTTPS 필수 + Bearer + `read_only` 적용, **DELETE 미제공**) |

> 참고: 무손실 원본 원두 이미지가 포함된 백업 JSON(`2.8 MiB+`) 및 대용량 요청을 수용하기 위해 HTTP 본문 제한(`DefaultBodyLimit`)을 **`64 MiB`**로 설정합니다.

### 4.2 Tauri v2 IPC 커맨드 (`cofestory-app`)

`health_check`, `get_db_revision`, `list_recipes`, `get_recipe`, `create_recipe`, `update_recipe`, `delete_recipe`, `list_cupping_notes`, `get_cupping_note`, `create_cupping_note`, `update_cupping_note`, `delete_cupping_note`, `list_equipment`, `create_equipment`, `update_equipment`, `delete_equipment`, `list_beans`, `create_bean`, `update_bean`, `delete_bean`, `list_roasteries`, `create_roastery`, `update_roastery`, `delete_roastery`, `export_sync_snapshot`, `export_database`, `import_database`, `run_cloud_sync`, `run_configured_sync`, `get_sync_overview`, `update_sync_settings`, `detect_cloud_sync_folders`, `delete_sync_secret`, `pick_sync_folder`, `approve_quota_override`, `open_external_url`, `get_user_preferences`, `save_user_preferences`, `get_ai_config`, `update_ai_config`, `delete_ai_key`, `generate_ai_remote_token`, `delete_ai_remote_token`, `probe_local_llm`, `ai_chat`.

### 4.3 v0.4.0 AI 연동 아키텍처 (PC 로컬 + 외부 클라우드 + 앱 내 어시스턴트)

1. **PC 로컬 AI 클라이언트** (Claude Desktop, ChatGPT Desktop, Gemini CLI, Antigravity, 로컬 LLM):
   * **MCP stdio (`--mcp [--db <path>]`)**: `cofestory-server`와 `cofestory-app` 바이너리 모두에서 동작하며 로그는 `stderr`로 분리하고 `stdout`은 순수 JSON-RPC 2.0 프레임만 출력합니다.
   * **로컬 루프백 MCP HTTP 브리지 (`127.0.0.1:<port>`, 기본 `37210`)**: 데스크톱 앱(`cofestory-app`) 내 토글 가능한 HTTP MCP + OpenAPI 브리지로 PC 외부로 노출되지 않습니다.
   * **로컬 LLM (OpenAI 호환)**: Ollama(`http://localhost:11434/v1`), LM Studio(`http://localhost:1234/v1`), Open WebUI 등 연결 테스트/모델 목록 조회 및 도구 호출 미지원 모델용 데이터 요약 폴백을 지원합니다.
2. **외부 클라우드 AI 클라이언트** (Claude, ChatGPT, Gemini):
   * `POST /mcp` (Streamable HTTP, `Mcp-Session-Id` 지원, `localhost`·내부망 사설 IP/`.local`/단일 라벨 호스트명은 HTTP 허용, 공개 도메인·공인 IP 원격 접속 시 HTTPS 필수 — 자체 `rustls` TLS 또는 `X-Forwarded-Proto: https` 리버스 프록시; `X-Forwarded-Host`는 스푸핑 방지를 위해 신뢰하지 않음), `GET /api/openapi.json`, `/api/ai/v1/*`를 통해 연동하며 Bearer 토큰(`COFESTORY_API_TOKEN` 또는 보안 저장소 발급 토큰)으로 인증합니다.
3. **권한 정책**:
   * **조회·생성·수정**만 지원하며 **삭제 도구 및 DELETE 엔드포인트는 제공하지 않습니다.**
   * 전역 **`읽기 전용 모드`** 토글이 SQLite에 저장되며 MCP·OpenAPI/AI-v1·앱 내 어시스턴트 전반에 실시간으로 적용됩니다.
4. **깔끔한 UI**:
   * 설정 화면의 `AI 연동` 카드는 `읽기 전용 모드` 토글 + 3탭(`PC 클라이언트` | `외부 클라이언트` | `앱 내 어시스턴트`) + 클라이언트별 선택 필 구조로 필요한 설정 스니펫만 간결하게 표시합니다.
   * `유틸 → AI 어시스턴트` 탭에서 로컬/클라우드 제공자를 선택해 바로 대화할 수 있습니다.

### 4.4 실시간 자동 갱신 (v0.4.4)

새로고침 없이 모든 쓰기(웹 UI, 다른 기기, 동기화, 외부 `--mcp` stdio 프로세스)를 화면에 반영합니다.

1. **변경 감지**: 단일 행 테이블 `db_revision(rev, updated_at)`을 `recipes`, `cupping_notes`, `equipment`, `beans`, `roasteries`, `user_preferences`의 `INSERT`/`UPDATE`/`DELETE` SQLite 트리거가 증가시킵니다. DB 수준에서 동작하므로 쓰기 주체(프로세스)와 무관합니다.
2. **전파**: `GET /api/events`는 연결 직후 현재 리비전을 보내고, 이후 HTTP 쓰기는 즉시, 외부 프로세스의 쓰기는 `1.5초` 주기 확인으로 감지해 전송합니다(`15초` keep-alive).
3. **UI 갱신**: `EventSource` 수신에 더해 화면이 보이는 동안 `3초`마다 리비전을 확인하고, 탭이 다시 보일 때도 즉시 확인합니다(SSE 차단 프록시 및 Tauri IPC 대응). 새 리비전이면 데이터를 백그라운드로 다시 읽고 값이 바뀐 목록만 갱신합니다.
4. **종료**: SSE 연결이 남아 있어도 서버는 종료 신호 후 최대 `2초`만 대기하고 `OnExit` 동기화를 수행합니다.

---

## 5. 스토리지 및 클라우드 동기화 설계

### 5.1 Local-First 아키텍처

오프라인 환경(모바일, 데스크톱)에서도 즉각적인 응답성을 보장하기 위해 **Local-First** 방식을 채택합니다.

* **로컬 저장소**: `SQLite` (`sqlx` 런타임 쿼리 + 마이그레이션 자동 실행, `PRAGMA foreign_keys = ON`).
* **테이블**: `recipes`, `cupping_notes` (`0011`에서 `tds_percent`, `extraction_yield_percent` 추가), `equipment`, `beans`, `roasteries`, `sync_settings`, `user_preferences`, `app_sequences`, `db_revision` (`is_deleted` 및 `updated_at` 인덱스 포함).
* **클라우드 동기화**: **Apache OpenDAL** (`opendal`)을 활용하여 단일 인터페이스로 스토리지 백엔드를 추상화합니다.
  * 지원 대상: `LocalFs`, `WebDav` (NAS 연동용), `GoogleDrive`, `OneDrive`, `Dropbox`.

### 5.2 동기화 전략

* **데이터 직렬화**: 레시피와 커핑 노드를 `SyncSnapshot` JSON(`/CofeStoryData/snapshot.json`, Tombstone 포함)으로 직렬화하여 업로드/다운로드합니다.
* **충돌 해결 (LWW)**: 레코드별 `updated_at` 타임스탬프 기반의 **Last-Write-Wins** 전략을 사용합니다. 동일 타임스탬프 충돌 시에는 결정론적으로 `is_deleted = true`(Tombstone)를 우선 유지하여 삭제 누락을 방지합니다.
* **개인 클라우드 연결 (`CloudConnectionMode`, v0.5.0)**: `GoogleDrive`, `OneDrive`, `Dropbox`는 두 방식을 지원하며 앱 자체 OAuth 로그인은 제공하지 않습니다.
  * `synced_folder`: `root`를 로컬 폴더로 열어 `CofeStoryData/snapshot.json`을 읽고 씁니다. 업로드는 제공자의 데스크톱 클라이언트가 담당합니다. `detect_cloud_sync_folders`가 설치된 클라이언트의 폴더를 찾아 제안하며, 경로는 서버(또는 네이티브 앱)가 실행 중인 컴퓨터 기준입니다.
  * `api_key`: 사용자가 입력한 API 키(액세스 토큰)로 OpenDAL 백엔드에 직접 연결하며 `root`는 원격 루트 경로입니다. `mode`가 없는 기존 설정은 이 방식으로 읽습니다.
* **보안 정보**: API 키와 WebDAV 비밀번호는 쓰기 전용으로 보안 저장소에만 보관합니다. 요청의 값이 비어 있으면 동기화 직전에 저장된 값을 사용합니다.

---

## 6. UI/UX 설계

* **프레임워크**: Leptos CSR (Rust WASM + Trunk) + 자체 완결형 Modern CSS (Node/외부 CDN 빌드 의존성 없음).
* **테마**: 스페셜티 커피 감성의 라이트/다크 컬러 토큰 (`color-scheme: light dark`, `light-dark()` + `prefers-color-scheme` 폴백), 설정 화면에서 3상태 테마 전환(`시스템`, `라이트`, `다크`).
* **플레이버 휠 & Sensory Lexicon**: SCA/WCR 플레이버 휠 9대 카테고리·85개 향미를 인터랙티브 선버스트 SVG로 탐색하며, 향미 클릭 시 공식 [World Coffee Research Sensory Lexicon v2.0](https://worldcoffeeresearch.org/resources/sensory-lexicon) 정의와 `Reference` / `Intensity` / `Preparation` 반응형 기준표(`@container`) 및 출처를 표시합니다. 외부 링크는 `open_external_url` IPC(Tauri) / `window.open`(Web)을 통해 기본 브라우저로 엽니다.
* **커피 품종 카탈로그 (`커피 품종`)**: [World Coffee Research Coffee Varieties Catalog](https://varieties.worldcoffeeresearch.org/) 계통도를 기반으로 아라비카·로부스타 13개 유전 그룹 SVG 맵과 검색/필터 카드를 제공하며, 각 품종 클릭 시 공식 WCR 상세 페이지로 이동합니다.
* **반응형 레이아웃 & 내비게이션**: 데스크톱 좌측 사이드바는 접이식 3대 그룹(**`브루잉`**: `레시피`, `타이머`, `브루잉 노트` / **`관리`**: `기물 관리`, `원두 관리` / **`유틸`**: `플레이버 휠`, `커피 품종`, `AI 어시스턴트`) + **`설정`**으로 구성됩니다. 초기 화면은 데스크톱·모바일 모두 **홈 대시보드**(등록 현황 + 전체 기능 바로가기)입니다(v0.4.5). 모바일(`<= 820px`)은 고정 **하단 5탭**(`홈`/`브루잉`/`관리`/`유틸`/`설정`)과 현재 섹션의 화면을 전환하는 **상단 서브탭**을 제공합니다. `viewport-fit=cover`와 `env(safe-area-inset-*)`로 노치·홈 인디케이터 영역을 처리합니다.
* **튜토리얼 & 매뉴얼 모달 (v0.4.4)**: 첫 접속 시 5단계 튜토리얼을 표시하고 완료 여부를 `UserPreferences.tutorial_completed`에 저장합니다(서버 단위로 공유). `?` 버튼은 기능별 요약 매뉴얼을 열며, 두 모달 모두 `설정 → 일반`에서 다시 열 수 있습니다.
* **설정 화면 (v0.4.4)**: `일반` / `동기화` / `백업` / `AI 연동` 4개 탭으로 구성하고 실행 모드 UI를 제거했습니다. Google Drive와 OpenDAL 저장소(Local FS, WebDAV, OneDrive, Dropbox)는 하나의 **클라우드 동기화** 카드에서 저장소 방식만 선택하도록 통합했습니다.
* **동기화 설정 (v0.5.0)**: 개인 클라우드는 `연결 방식` 토글로 동기화 폴더와 API 키를 전환합니다. 입력값은 저장소별로 유지되며, `설정 저장`(저장만)과 `지금 동기화`(실행 후 저장)를 분리했습니다. 네이티브 앱은 `폴더 찾아보기`를 추가로 제공합니다.
* **바리에이션 레시피 UI (v0.5.0)**: 레시피 폼에서 `일반 브루잉`/`바리에이션`을 선택하고 프리셋 5종 또는 직접 입력으로 재료를 편집합니다. `일반 브루잉`으로 저장하면 재료를 저장하지 않습니다. 분류 필터는 `RecipeFilterState.filter_category`에 저장합니다.
* **레시피 검색 & 필터 (v0.4.5, `cofestory-core::search`)**:
  * `matches_recipe_query`는 이름·드리퍼·그라인더·필터·설명·물 추천·메모를 대상으로 공백으로 나눈 모든 토큰의 부분 일치(LIKE, AND)와 한글 초성 일치를 대소문자 구분 없이 검사합니다.
  * `recipe_matches_dripper_type`은 드리퍼 종류(`cone`/`flat_bottom`/`hybrid`/`switch`)를 등록된 기물의 형태로 판정하고, 형태가 없으면 드리퍼 이름으로 추정합니다.
  * 선택한 드리퍼와 종류는 `RecipeFilterState`의 `filter_dripper`, `filter_dripper_type`에 저장합니다(`#[serde(default)]`로 기존 JSON과 호환).
* **v0.3.0 레시피 & 동기화 2줄 타이머 (`BrewTimerPlan`)**:
  * 레시피 카드에는 제목·드리퍼·1줄 `description`만 노출하며, 상세 모달은 스펙 카드(드리퍼/필터/물 추천/원두·비율·물·온도·시간/그라인더·분쇄도) + 색상 구분 단계 타임라인(`푸어` 파랑, `대기` 주황, `밸브` 다크, 누적 물량 유지)으로 구성합니다.
  * 타이머는 단일 시계 기준으로 1줄(드립 `푸어`/`대기` + `센터푸어`/`서클푸어`)과 2줄(스위치 `닫힘`/`열림`)을 동기화하고, 스위치 전환 10초 전부터 카운트다운 알림을 표시합니다.
* **v0.3.0 원두 관리 4대 분류, 정렬 및 영속 사용자 설정 (`user_preferences`)**:
  * 기본 정보(제품 이름, 원두 구분·블렌드, 향미, 제품 링크, 제품 이미지, 원두 소진) 하단에 4개 접이식 분류(`생두 · 산지 정보`, `로스팅 정보`, `원두 품질 지표`, `설명 · 메모`)를 배치하고, 폼 하단 중앙의 `필드 편집` 버튼으로 여는 네이티브 `<dialog>` 모달에서 표시 항목을 토글할 수 있으며, 전문 항목 전용 `!` 툴팁(`InfoTip`)을 제공합니다.
  * **레시피·원두 정렬 및 사용자 지정 순서**: 레시피(`이름`/`등록 일자`/`수정 일자` 오름·내림차순, `사용자 지정`)와 원두(`로스팅 일자`/`등록 일자`/`이름` 오름·내림차순, `사용자 지정`) 정렬을 제공하며, 사용자 지정 모드에서는 카드별 `↑`/`↓` 버튼으로 순서를 변경합니다.
  * `user_preferences` 테이블(`0012_v0_3_0_recipes_beans_prefs.sql`)로 레시피·원두 필터, 정렬 기준, 사용자 지정 순서, 원두 필드 노출 설정을 저장하여 앱/서버 재시작 후에도 유지합니다.
  * **통일된 모바일 친화 접이식 폼**: 레시피(기물·물 추천 / 기본 추출 조건 / 차수별 추출·타임라인 / 메모)와 브루잉 노트 작성·상세 보기(기물·분쇄 조건 / 추출 변수·수율 계산 / 맛 평가 / 향미 노트·커피 메모)도 원두 관리와 동일한 접이식 아코디언 패턴을 적용합니다.
* **브루잉 노트 TDS·수율 및 듀얼 평가 기준**:
  * 선택적 `농도(TDS, %)` 입력 시 `수율(%) = 최종 추출량(g) × 농도(%) / 원두(g)`로 자동 계산·저장하며 소수점 2째 자리(끝자리 `0` 생략)로 표시합니다.
  * 설정에서 기본값을 지정할 수 있는 **기존 점수 체계**(5축 `1~5` + 수동 `100`점)와 **CoE 맛 평가 기준**(8항목 `0~8` + 기본 `36`점 자동 합산)을 지원하며 `RadarChart`는 5축/8축을 모두 렌더링합니다.
* **레시피 카드 & 타임라인**: 카드에는 축약 추출 흐름 스트립(`RecipeMiniFlow`: `45g ─ 45s ▸ 60g (105g) ...`)을 표시하고, 상세 모달·미리보기 타임라인의 `분:초` 열은 `추출 타임라인` 제목과 좌측 정렬됩니다.
* **입력·알림 UX**: 분할형 `DateInput`(`YYYY-MM-DD`, 년→월→일 자동 이동 및 `Tab` 순차 이동, 달력 선택기 병행), 비비밀번호 입력 전반의 `autocomplete="off"`, 우측 상단 자동 소멸 토스트(성공 4초/오류 6초, hover·focus 시 일시정지, 탭·화면 전환 시 즉시 닫기).
* **접근성 및 모던 웹 표준**: 네이티브 `<dialog>`(`showModal()`), `<search>` 필터 폼, `<fieldset>`/`<legend>` 라디오 그룹, `:user-invalid` 지연 유효성 검증, 48px 최소 터치 타겟.

---

## 7. 빌드 및 배포 전략 (CI/CD)

GitHub Actions로 PR 검증(CI) 및 `main` 브랜치 병합 시 릴리즈 빌드(CD)를 자동화합니다. PR 생성 시에도 각 릴리즈 환경(Linux 서버, Windows `x86_64`, macOS `arm64`/`x86_64`)의 빌드 및 테스트를 함께 검증합니다.

v0.4.5부터 GitHub Release에는 **서버 바이너리 3종**(Linux musl, Windows `x86_64`, macOS Universal)만 게시합니다. 아래 표의 Desktop·Android·iOS 앱은 소스에서 직접 빌드하는 타겟입니다.

| 타겟 플랫폼 | 빌드 도구 / 타겟 트리플 | 산출물 |
| :--- | :--- | :--- |
| **Desktop macOS** | `cargo tauri build --target universal-apple-darwin` | `.dmg`, `.tar.gz` (Universal Binary) |
| **Desktop Windows** | `cargo tauri build --target x86_64-pc-windows-msvc` | `.msi`, `.zip` |
| **Android** | `cargo tauri android build` | `.apk` |
| **iOS** | `cargo tauri ios build` | `.ipa` (macOS 러너 + 서명 필요) |
| **Server Linux** | `cargo build --release -p cofestory-server --target x86_64-unknown-linux-musl` | `cofestory-server-linux-x86_64.tar.gz` (완전 정적 바이너리, `glibc` 비의존) |
| **Server Windows** | `cargo build --release -p cofestory-server --target x86_64-pc-windows-msvc` | `cofestory-server-windows-x86_64.zip` |
| **Server macOS** | `aarch64-apple-darwin` + `x86_64-apple-darwin` 빌드 후 `lipo -create` | `cofestory-server-macos-universal.tar.gz` (Universal Binary) |
| **Docker** | `docker build -f docker/Dockerfile` (`rust:1-alpine` + `alpine:3`) | Alpine Docker Image |

모든 서버 빌드는 `trunk build --release --no-default-features --features web`을 먼저 실행해 WASM UI를 바이너리에 내장하며, 패키징 전에 `--mcp` ping 스모크 테스트를 수행합니다.

**서버 실행 모드 환경 변수 (`COFESTORY_SERVER_MODE`):**

* `web` (기본값): 내장 Leptos WASM 웹 UI와 `/api/*` REST API를 함께 서빙합니다 (웹 브라우저 접속 및 앱 원격 연결 모두 지원).
* `api` (별칭: `app`, `api_only`, `api-only`, `headless`): 네이티브 데스크톱/모바일 앱 전용 API 서버로 동작하며, 웹 UI(`/`, SPA 폴백) 요청에는 `404 Not Found` JSON 안내를 반환합니다.
* Docker Compose 배포는 `docker/docker-compose.yml`과 `docker/.env.example`을 기본으로 제공하며, `SIGTERM`/`SIGINT` 종료 시 `OnExit` 동기화 플러시를 수행합니다.

---

## 8. 주요 기술 스택 요약

* **언어**: Rust (2024 Edition)
* **데스크톱/모바일 프레임워크**: Tauri v2
* **프론트엔드 UI**: Leptos CSR (Rust WASM) + Trunk + Modern CSS
* **웹 서버**: Axum + Tokio + `rust-embed`
* **로컬 DB**: SQLite (`sqlx`)
* **클라우드 스토리지 추상화**: Apache OpenDAL (`opendal`)
* **직렬화 / 에러**: `serde`, `serde_json`, `thiserror`, `anyhow`
