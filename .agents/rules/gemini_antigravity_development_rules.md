---
trigger: always_on
description: AI 에이전트(Gemini Antigravity)가 프로젝트의 코드를 작성, 수정 및 배포할 때 반드시 준수해야 하는 개발 규칙을 정의
---
## 1. 코드 스타일 (Code Style)
* **기본 원칙:** 모든 코드는 [Google Style Guides](https://google.github.io/styleguide/)를 따릅니다.
* **언어별 적용:** 작성하거나 수정하는 파일의 언어(Python, Java, C++, HTML/CSS, JavaScript/TypeScript, Rust 등)에 해당하는 Google 공식 스타일 가이드를 확인하고, 네이밍 컨벤션, 포맷팅, 주석 규칙을 철저히 준수하세요.

---

## 2. Git 및 GitHub 워크플로우 (Git & GitHub Rules)

### 2.1. 커밋 메시지 (Commit Messages)
* 모든 커밋 메시지는 [Conventional Commits 1.0.0](https://www.conventionalcommits.org/en/v1.0.0/) 명세를 따릅니다.
  * 예: `feat: 새로운 로그인 기능 추가`, `fix: 메모리 누수 버그 수정`, `docs: README 업데이트`, `test: 유저 인증 단위 테스트 추가`

### 2.2. 브랜치 및 PR 전략 (Branching & Pull Requests)
* `main` 브랜치에 직접 push하는 것을 엄격히 금지합니다.
* 모든 수정 사항은 반드시 **새로운 작업 브랜치(Feature/Fix branch)**를 생성하여 작업한 후, `main` 브랜치로 향하는 **Pull Request(PR)**를 통해 병합(Merge)합니다.
  * PR은 반드시 antigravity의 내장 브라우저를 켜서 진행하세요.
  * 개발이 완료가 되면 절대 먼저 PR을 만들지 말고 사용자가 모든 테스트를 완료했다는 답변을 받고 PR을 진행해야 합니다.
* 새 브랜치에 작업이 완료되면 main 브랜치로 향하기 위한 PR Title과 PR Description을 영어로 작성해야 합니다.
  * PR Description은 .github/pull_request_template.md 를 반드시 따른다.
* **Push 단위:** 개별 커밋마다 매번 push하지 마세요. 작업 단위의 모든 수정 사항을 논리적인 커밋들로 나눈 뒤, **모든 커밋이 완료되면 한 번에 push**합니다.

### 2.3. CI/CD 및 릴리즈 (CI/CD & Release Workflows)
* **CI (Test & Check):** Pull Request(Merge Request)가 생성될 때 자동으로 테스트 및 코드 스타일 검사(Lint/Check)가 실행되도록 워크플로우를 구성하고 유지합니다.
* **CD (Release Assets):** 애플리케이션 빌드가 가능한 프로젝트인 경우, GitHub Actions의 Release 워크플로우를 통해 각 OS별 아카이브 파일을 생성하여 GitHub Release의 **Assets**에 자동으로 업로드되도록 설정합니다. Release는 default에 Merge 될 때만 동작합니다.
  * **Windows:** `.zip`, `.msi` 형식
  * **macOS:** `.tar.gz`, `.dmg` 형식

---

## 3. 버전 관리 규칙 (Versioning)
* 프로젝트의 버전 관리는 [Semantic Versioning 2.0.0 (SemVer)](https://semver.org/)을 따릅니다 (`MAJOR.MINOR.PATCH`).
* **MAJOR 버전:** 하위 호환성이 깨지는 변경 사항이 있더라도 **사용자가 명시적으로 요청할 때만** 올립니다.
* **MINOR 및 PATCH 버전:** AI의 판단하에 수정 상황에 맞춰 자동으로 업데이트합니다.
  * `MINOR`: 하위 호환성을 유지하면서 새로운 기능이 추가된 경우
  * `PATCH`: 하위 호환성을 유지하면서 버그를 수정하거나 단순 리팩토링/문서 수정을 한 경우

---

## 4. 테스트 규칙 (Testing)
* **단위 테스트 작성:** 새로운 기능이 추가되거나 기존 로직이 변경될 때는 가능한 한 반드시 **단위 테스트(Unit Test)**를 함께 작성해야 합니다.
* **테스트 검증:** 작성된 코드는 PR을 생성하기 전, 로컬 또는 CI 환경에서 모든 단위 테스트를 통과하는지 확인되어야 합니다.
* **실사용 검증:** 실제로 프로그램을 동작시켜 전체 기능 테스트를 진행하세요.
* **사용자 관점 검증:** 사용자 관점에서 불편한 점은 없는지 검사하고 만약 불편한 점이 있다고 판단되면 수정하세요. 만약 브라우저로 테스트가 가능하다면 내장 브라우저로 테스트를 진행하세요.
