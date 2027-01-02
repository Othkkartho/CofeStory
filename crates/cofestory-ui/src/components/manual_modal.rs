use leptos::prelude::*;

const MANUAL_LANG_STORAGE_KEY: &str = "cofestory_manual_lang";

/// Display language of the manual. Independent of the rest of the (Korean) UI.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum ManualLang {
    #[default]
    Ko,
    En,
}

impl ManualLang {
    const ALL: [Self; 2] = [Self::Ko, Self::En];

    /// BCP 47 tag, also used as the persisted value.
    const fn code(self) -> &'static str {
        match self {
            Self::Ko => "ko",
            Self::En => "en",
        }
    }

    /// Falls back to Korean for missing or unknown values.
    #[cfg(any(target_arch = "wasm32", test))]
    fn from_code(code: &str) -> Self {
        Self::ALL
            .into_iter()
            .find(|lang| lang.code() == code)
            .unwrap_or_default()
    }

    const fn label(self) -> &'static str {
        match self {
            Self::Ko => "한국어",
            Self::En => "English",
        }
    }

    const fn text(self) -> &'static ManualText {
        match self {
            Self::Ko => &TEXT_KO,
            Self::En => &TEXT_EN,
        }
    }

    const fn tabs(self) -> &'static [ManualTab; 5] {
        match self {
            Self::Ko => &TABS_KO,
            Self::En => &TABS_EN,
        }
    }
}

fn read_manual_lang() -> ManualLang {
    #[cfg(target_arch = "wasm32")]
    {
        web_sys::window()
            .and_then(|w| w.local_storage().ok().flatten())
            .and_then(|s| s.get_item(MANUAL_LANG_STORAGE_KEY).ok().flatten())
            .map(|code| ManualLang::from_code(&code))
            .unwrap_or_default()
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        ManualLang::default()
    }
}

fn write_manual_lang(lang: ManualLang) {
    #[cfg(target_arch = "wasm32")]
    {
        if let Some(storage) = web_sys::window().and_then(|w| w.local_storage().ok().flatten()) {
            let _ = storage.set_item(MANUAL_LANG_STORAGE_KEY, lang.code());
        }
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        let _ = (MANUAL_LANG_STORAGE_KEY, lang);
    }
}

/// Modal chrome strings.
struct ManualText {
    title: &'static str,
    replay_tutorial: &'static str,
    close: &'static str,
    lang_group: &'static str,
    topics: &'static str,
    zoom_image: &'static str,
    close_zoom: &'static str,
}

static TEXT_KO: ManualText = ManualText {
    title: "사용 매뉴얼",
    replay_tutorial: "튜토리얼 다시 보기",
    close: "닫기",
    lang_group: "도움말 언어 선택",
    topics: "매뉴얼 주제",
    zoom_image: "이미지 확대 보기",
    close_zoom: "확대 닫기",
};

static TEXT_EN: ManualText = ManualText {
    title: "User Manual",
    replay_tutorial: "Replay Tutorial",
    close: "Close",
    lang_group: "Manual language",
    topics: "Manual topics",
    zoom_image: "Zoom image",
    close_zoom: "Close zoom",
};

#[derive(Clone, Copy)]
struct ManualImage {
    src: &'static str,
    alt: &'static str,
    caption: &'static str,
    portrait: bool,
}

struct ManualTopic {
    heading: &'static str,
    points: &'static [&'static str],
    image: Option<ManualImage>,
}

struct ManualTab {
    label: &'static str,
    topics: &'static [ManualTopic],
}

static TABS_KO: [ManualTab; 5] = [
    ManualTab {
        label: "시작하기",
        topics: &[
            ManualTopic {
                heading: "서버 실행 (Windows · macOS · Linux)",
                points: &[
                    "Windows: cofestory-server-windows-x86_64.zip 압축 해제 후 cofestory-server.exe --open 실행",
                    "macOS: cofestory-server-macos-universal.tar.gz 압축 해제 후 ./cofestory-server --open 실행",
                    "Linux: cofestory-server-linux-x86_64.tar.gz 압축 해제 후 ./cofestory-server 실행",
                    "브라우저에서 http://localhost:3000 접속",
                ],
                image: None,
            },
            ManualTopic {
                heading: "홈 · 메뉴 구성",
                points: &[
                    "홈: 등록 현황과 모든 기능의 바로가기",
                    "브루잉: 레시피, 타이머, 브루잉 노트",
                    "관리: 기물, 원두",
                    "유틸: 플레이버 휠, 커피 품종, AI 어시스턴트",
                    "설정: 테마, 동기화, 백업, AI 연동",
                ],
                image: Some(ManualImage {
                    src: "/assets/manual/home.png",
                    alt: "왼쪽 메뉴와 기능 바로가기가 있는 CofeStory 홈 화면",
                    caption: "홈 화면에서 등록 현황을 보고 원하는 기능으로 바로 이동합니다.",
                    portrait: false,
                }),
            },
            ManualTopic {
                heading: "모바일 접속",
                points: &[
                    "PC와 같은 Wi-Fi에 연결합니다.",
                    "모바일 브라우저에서 http://<PC의 IP>:3000을 엽니다.",
                    "화면 아래 탭으로 홈, 브루잉, 관리, 유틸, 설정을 오갑니다.",
                    "연결되지 않으면 PC 방화벽에서 3000번 포트를 허용하세요.",
                ],
                image: Some(ManualImage {
                    src: "/assets/manual/mobile-home.png",
                    alt: "하단 탭 5개가 있는 모바일 홈 화면",
                    caption: "모바일에서는 메뉴가 화면 아래 탭으로 표시됩니다.",
                    portrait: true,
                }),
            },
            ManualTopic {
                heading: "실시간 자동 갱신",
                points: &["다른 기기나 AI가 바꾼 내용도 F5 없이 자동으로 반영됩니다."],
                image: None,
            },
        ],
    },
    ManualTab {
        label: "브루잉",
        topics: &[
            ManualTopic {
                heading: "레시피",
                points: &[
                    "핫/아이스를 고르고 원두량, 물량, 차수별 푸어를 입력합니다.",
                    "스위치 드리퍼는 차수마다 열림/닫힘과 오픈 시간을 정할 수 있습니다.",
                    "추천하는 물을 함께 적어 둘 수 있습니다.",
                    "'바리에이션'을 고르면 우유, 연유, 토닉워터 같은 재료와 넣는 시점(추출 전/후)을 적습니다.",
                    "카페오레, 연유 드립, 드립 토닉 등은 프리셋 버튼으로 바로 채울 수 있습니다.",
                    "필드 편집에서 쓰지 않는 항목을 숨길 수 있습니다.",
                ],
                image: Some(ManualImage {
                    src: "/assets/manual/recipes.png",
                    alt: "우유가 들어가는 카페오레 바리에이션 레시피의 상세 화면",
                    caption: "바리에이션 레시피 상세: 재료, 비율, 차수별 추출 단계를 한눈에 봅니다.",
                    portrait: false,
                }),
            },
            ManualTopic {
                heading: "타이머",
                points: &[
                    "드립 트랙은 붓는 구간(파랑)과 기다리는 구간(주황)을 보여줍니다.",
                    "스위치 트랙은 밸브를 열고 닫을 시점을 보여주며, 전환 10초 전부터 알려줍니다.",
                    "트랙 아래 여러 줄 눈금에서 차수별 시작·푸어 완료·밸브 전환·목표 시각을 확인합니다.",
                    "바리에이션 재료는 준비 단계와 완성 단계에 표시됩니다.",
                    "추출이 끝나면 바로 브루잉 노트를 작성할 수 있습니다.",
                ],
                image: Some(ManualImage {
                    src: "/assets/manual/timer.png",
                    alt: "드립 트랙, 스위치 트랙과 시각 눈금이 표시된 브루잉 타이머",
                    caption: "드립·스위치 트랙과 차수별 시각 눈금을 함께 보여주는 타이머입니다.",
                    portrait: false,
                }),
            },
            ManualTopic {
                heading: "브루잉 노트",
                points: &[
                    "분쇄도, 온도, 시간처럼 매번 달라지는 값을 기록합니다.",
                    "추출량과 TDS를 입력하면 수율(EY)이 자동 계산됩니다.",
                    "평가 방식은 기존 (100점)과 CoE 중에서 고릅니다.",
                    "기존 방식은 아로마·산미·단맛·쓴맛·바디감을 5축 차트로 보여줍니다.",
                ],
                image: Some(ManualImage {
                    src: "/assets/manual/notes.png",
                    alt: "TDS, 수율과 5축 레이더 차트가 표시된 브루잉 노트 목록",
                    caption: "노트 카드에서 TDS, 수율, 종합 점수와 5축 맛 차트를 확인합니다.",
                    portrait: false,
                }),
            },
        ],
    },
    ManualTab {
        label: "기물 · 원두",
        topics: &[
            ManualTopic {
                heading: "기물 · 그라인더 캘리브레이션",
                points: &[
                    "그라인더, 드리퍼, 필터를 등록해 레시피와 노트에서 선택합니다.",
                    "그라인더에 최대 클릭 수와 기준점 3개를 입력하면 캘리브레이션됩니다.",
                    "클릭↔마이크론 값은 양방향으로 환산되며 소수점 클릭도 지원합니다.",
                ],
                image: Some(ManualImage {
                    src: "/assets/manual/equipment-calibration.png",
                    alt: "Comandante C40의 클릭과 마이크론 변환 창",
                    caption: "그라인더의 '자세히 보기'에서 클릭과 마이크론을 서로 변환합니다.",
                    portrait: false,
                }),
            },
            ManualTopic {
                heading: "원두 #번호 아카이빙",
                points: &[
                    "원두를 등록하면 #1, #2처럼 번호가 자동으로 붙습니다.",
                    "원두를 삭제해도 그 번호는 다시 쓰이지 않습니다.",
                    "원두 관리 화면이나 설정에서 자동 번호를 켜고 끌 수 있습니다.",
                    "다 마신 원두는 '원두 소진'을 체크하면 기록을 남긴 채 보관됩니다.",
                ],
                image: Some(ManualImage {
                    src: "/assets/manual/beans.png",
                    alt: "번호가 붙은 원두 카드 3개가 있는 원두 관리 화면",
                    caption: "원두마다 고유 번호, 로스팅 날짜와 경과일, 향미가 표시됩니다.",
                    portrait: false,
                }),
            },
            ManualTopic {
                heading: "날짜 입력",
                points: &[
                    "YYYY-MM-DD를 직접 입력하거나 달력 버튼을 눌러 고릅니다.",
                    "달력은 Safari를 포함한 모든 브라우저에서 같은 방식으로 열립니다.",
                ],
                image: None,
            },
            ManualTopic {
                heading: "로스터리",
                points: &["원두에 로스팅 업체를 입력하면 로스터리 목록에 자동 등록됩니다."],
                image: None,
            },
        ],
    },
    ManualTab {
        label: "유틸 · AI",
        topics: &[
            ManualTopic {
                heading: "플레이버 휠 · WCR 향미 사전",
                points: &[
                    "향미를 누르면 WCR 향미 사전(85개)의 설명을 볼 수 있습니다.",
                    "정의와 함께 기준 시료, 강도, 준비 방법을 확인합니다.",
                    "한국어나 영어로 향미를 검색할 수 있습니다.",
                ],
                image: Some(ManualImage {
                    src: "/assets/manual/flavor-wheel.png",
                    alt: "장미 향미의 WCR 사전 설명과 플레이버 휠",
                    caption: "향미를 고르면 휠 위쪽에 WCR 향미 사전 설명이 표시됩니다.",
                    portrait: false,
                }),
            },
            ManualTopic {
                heading: "커피 품종",
                points: &["WCR 자료를 바탕으로 한 품종 계통도를 살펴볼 수 있습니다."],
                image: None,
            },
            ManualTopic {
                heading: "AI 어시스턴트 · MCP",
                points: &[
                    "설정에서 AI 제공자를 연결하면 내 기록을 바탕으로 대화할 수 있습니다.",
                    "Claude Desktop 같은 외부 앱은 MCP로 연결합니다.",
                    "\"#3 원두 알려줘\"처럼 번호로 원두를 조회할 수 있습니다.",
                    "읽기 전용 모드를 켜면 AI가 기록을 만들거나 수정할 수 없습니다.",
                ],
                image: None,
            },
        ],
    },
    ManualTab {
        label: "동기화 · 백업",
        topics: &[
            ManualTopic {
                heading: "클라우드 동기화",
                points: &[
                    "Google Drive, Local FS, WebDAV, OneDrive, Dropbox를 지원합니다.",
                    "Google Drive, OneDrive, Dropbox는 '동기화 폴더 지정'을 권장합니다. 지정한 폴더에 저장하면 데스크톱 앱이 자동으로 업로드합니다.",
                    "웹·NAS·Docker에서는 서버가 실행 중인 컴퓨터의 폴더 경로를 입력하세요.",
                    "'API 키 연결'을 고르면 액세스 토큰으로 직접 연결합니다. 키는 보안 저장소에만 보관됩니다.",
                    "양쪽에 같은 기록이 있으면 나중에 수정한 내용이 남습니다.",
                ],
                image: Some(ManualImage {
                    src: "/assets/manual/sync-settings.png",
                    alt: "동기화 시점, 저장소, 연결 방식을 고르는 동기화 설정 화면",
                    caption: "설정 → 동기화에서 저장소와 연결 방식(동기화 폴더 또는 API 키)을 고릅니다.",
                    portrait: false,
                }),
            },
            ManualTopic {
                heading: "동기화 시점",
                points: &["수동, 저장할 때, 종료할 때 중에서 설정에서 고릅니다."],
                image: None,
            },
            ManualTopic {
                heading: "JSON 백업",
                points: &[
                    "설정에서 전체 데이터를 JSON 파일로 내보냅니다.",
                    "가져올 때는 기존 데이터와 병합하거나 전체를 교체할 수 있습니다.",
                ],
                image: None,
            },
        ],
    },
];

static TABS_EN: [ManualTab; 5] = [
    ManualTab {
        label: "Getting Started",
        topics: &[
            ManualTopic {
                heading: "Run the server (Windows · macOS · Linux)",
                points: &[
                    "Windows: extract cofestory-server-windows-x86_64.zip, then run cofestory-server.exe --open",
                    "macOS: extract cofestory-server-macos-universal.tar.gz, then run ./cofestory-server --open",
                    "Linux: extract cofestory-server-linux-x86_64.tar.gz, then run ./cofestory-server",
                    "Open http://localhost:3000 in your browser.",
                ],
                image: None,
            },
            ManualTopic {
                heading: "Home & menus",
                points: &[
                    "Home (홈): your record counts and shortcuts to every feature",
                    "Brewing (브루잉): recipes, timer, brewing notes",
                    "Manage (관리): gear, beans",
                    "Utilities (유틸): flavor wheel, coffee varieties, AI assistant",
                    "Settings (설정): theme, sync, backup, AI connections",
                ],
                image: Some(ManualImage {
                    src: "/assets/manual/home.png",
                    alt: "CofeStory home screen with the side menu and feature shortcuts",
                    caption: "The home screen shows your record counts and shortcuts. Side menu: 브루잉 = Brewing, 관리 = Manage, 유틸 = Utilities, 설정 = Settings.",
                    portrait: false,
                }),
            },
            ManualTopic {
                heading: "Mobile access",
                points: &[
                    "Connect your phone to the same Wi-Fi as the PC.",
                    "Open http://<PC IP address>:3000 in the mobile browser.",
                    "Use the bottom tabs to switch between Home, Brewing, Manage, Utilities, and Settings.",
                    "If it does not connect, allow port 3000 in the PC firewall.",
                ],
                image: Some(ManualImage {
                    src: "/assets/manual/mobile-home.png",
                    alt: "Mobile home screen with five bottom tabs",
                    caption: "On mobile, the menu moves to the bottom tabs: 홈 (Home), 브루잉 (Brewing), 관리 (Manage), 유틸 (Utilities), 설정 (Settings).",
                    portrait: true,
                }),
            },
            ManualTopic {
                heading: "Live updates",
                points: &[
                    "Changes made on another device or by AI appear automatically, with no need to refresh.",
                ],
                image: None,
            },
        ],
    },
    ManualTab {
        label: "Brewing",
        topics: &[
            ManualTopic {
                heading: "Recipes",
                points: &[
                    "Choose hot or iced, then enter the coffee dose, water amount, and each pour.",
                    "For switch drippers, set the valve to open or closed and its opening time for each pour.",
                    "You can also note the water you recommend.",
                    "Choose Variation (바리에이션) to add ingredients such as milk, condensed milk, or tonic water, and whether they go in before or after brewing.",
                    "Preset buttons fill in café au lait, condensed milk drip, drip tonic, and more.",
                    "Hide fields you do not use with the field editor (필드 편집).",
                ],
                image: Some(ManualImage {
                    src: "/assets/manual/recipes.png",
                    alt: "Detail view of a café au lait variation recipe with milk",
                    caption: "A variation recipe (바리에이션) with its ingredients, ratio, and brew steps. 푸어 = pour, 대기 = wait.",
                    portrait: false,
                }),
            },
            ManualTopic {
                heading: "Timer",
                points: &[
                    "The drip track shows when to pour (blue) and when to wait (orange).",
                    "The switch track shows when to open and close the valve, with an alert starting 10 seconds before each change.",
                    "Staggered timestamps below the tracks mark each pour's start and finish, valve changes, and the target time.",
                    "Variation ingredients appear in the preparation and finishing steps.",
                    "When the brew ends, you can go straight to writing a brewing note.",
                ],
                image: Some(ManualImage {
                    src: "/assets/manual/timer.png",
                    alt: "Brewing timer with a drip track, a switch track, and timestamps",
                    caption: "The drip (드립) and switch (스위치) tracks share one time axis. 닫힘 = closed, 열림 = open, 목표 = target.",
                    portrait: false,
                }),
            },
            ManualTopic {
                heading: "Brewing notes",
                points: &[
                    "Record what changes from brew to brew, such as grind size, temperature, and time.",
                    "Enter the beverage weight and TDS to calculate extraction yield (EY) automatically.",
                    "Score with either the standard 100-point system or CoE.",
                    "The standard system plots aroma, acidity, sweetness, bitterness, and body on a 5-axis radar chart.",
                ],
                image: Some(ManualImage {
                    src: "/assets/manual/notes.png",
                    alt: "Brewing notes list with TDS, extraction yield, and a 5-axis radar chart",
                    caption: "Each note card shows TDS, extraction yield (수율), the overall score (종합), and a 5-axis flavor chart.",
                    portrait: false,
                }),
            },
        ],
    },
    ManualTab {
        label: "Gear & Beans",
        topics: &[
            ManualTopic {
                heading: "Gear & grinder calibration",
                points: &[
                    "Register grinders, drippers, and filters to select them in recipes and notes.",
                    "Enter a grinder's maximum clicks and three reference points to calibrate it.",
                    "Convert between clicks and microns in either direction. Decimal clicks are supported.",
                ],
                image: Some(ManualImage {
                    src: "/assets/manual/equipment-calibration.png",
                    alt: "Click and micron converter for a Comandante C40",
                    caption: "Open a grinder's details (자세히 보기) to convert between clicks (클릭 수) and microns (마이크론).",
                    portrait: false,
                }),
            },
            ManualTopic {
                heading: "Bean #N archiving",
                points: &[
                    "Each bean you add is numbered automatically: #1, #2, and so on.",
                    "A number is never reused, even after its bean is deleted.",
                    "Turn automatic numbering on or off on the beans screen or in Settings.",
                    "Check 원두 소진 (finished) when a bag is empty to archive it and keep its records.",
                ],
                image: Some(ManualImage {
                    src: "/assets/manual/beans.png",
                    alt: "Beans screen with three numbered bean cards",
                    caption: "Each card shows the bean's number, roast date, days since roasting, and flavors (향미). 번호 아카이빙 = number archiving.",
                    portrait: false,
                }),
            },
            ManualTopic {
                heading: "Entering dates",
                points: &[
                    "Type a date as YYYY-MM-DD or pick one with the calendar button.",
                    "The calendar works the same way in every browser, including Safari.",
                ],
                image: None,
            },
            ManualTopic {
                heading: "Roasteries",
                points: &[
                    "Enter a roaster on a bean and it is added to your roastery list automatically.",
                ],
                image: None,
            },
        ],
    },
    ManualTab {
        label: "Utilities & AI",
        topics: &[
            ManualTopic {
                heading: "Flavor wheel & WCR Sensory Lexicon",
                points: &[
                    "Select a flavor to read its entry in the WCR Sensory Lexicon (85 flavors).",
                    "Each entry has a definition, reference samples, their intensity, and how to prepare them.",
                    "Search for flavors in Korean or English.",
                ],
                image: Some(ManualImage {
                    src: "/assets/manual/flavor-wheel.png",
                    alt: "WCR lexicon entry for rose above the flavor wheel",
                    caption: "Select a flavor to see its WCR entry above the wheel. 기준 시료 = reference, 강도 = intensity, 준비 방법 = preparation.",
                    portrait: false,
                }),
            },
            ManualTopic {
                heading: "Coffee varieties",
                points: &["Explore a family tree of coffee varieties based on WCR data."],
                image: None,
            },
            ManualTopic {
                heading: "AI assistant & MCP",
                points: &[
                    "Connect an AI provider in Settings to chat about your own records.",
                    "Connect external apps such as Claude Desktop through MCP.",
                    "Look up beans by number, for example \"Tell me about bean #3\".",
                    "Turn on read-only mode to stop AI from creating or editing records.",
                ],
                image: None,
            },
        ],
    },
    ManualTab {
        label: "Sync & Backup",
        topics: &[
            ManualTopic {
                heading: "Cloud sync",
                points: &[
                    "Google Drive, Local FS, WebDAV, OneDrive, and Dropbox are supported.",
                    "For Google Drive, OneDrive, and Dropbox, we recommend the synced folder option (동기화 폴더 지정). CofeStory saves to that folder and the provider's desktop app uploads it.",
                    "On web, NAS, or Docker, enter a folder path on the computer running the server.",
                    "Choose the API key option (API 키 연결) to connect directly with an access token. Keys are kept only in secure storage.",
                    "If the same record exists on both sides, the most recent edit is kept.",
                ],
                image: Some(ManualImage {
                    src: "/assets/manual/sync-settings.png",
                    alt: "Sync settings with timing, storage, and connection options",
                    caption: "In 설정 → 동기화 (Settings → Sync), choose the storage (저장소 방식) and connection (연결 방식): synced folder (동기화 폴더 지정) or API key (API 키 연결).",
                    portrait: false,
                }),
            },
            ManualTopic {
                heading: "When to sync",
                points: &[
                    "In Settings, choose manual (수동), on save (저장 시), or on exit (종료 시).",
                ],
                image: None,
            },
            ManualTopic {
                heading: "JSON backup",
                points: &[
                    "Export all your data to a JSON file from Settings.",
                    "When importing, either merge with your current data or replace all of it.",
                ],
                image: None,
            },
        ],
    },
];

const PANEL_ID: &str = "manual-panel";

fn tab_id(idx: usize) -> String {
    format!("manual-tab-{idx}")
}

/// DOM id of the button that zooms `src`, used to restore focus after zooming.
fn figure_btn_id(src: &str) -> String {
    let file = src.rsplit('/').next().unwrap_or(src);
    format!("manual-figure-{}", file.trim_end_matches(".png"))
}

/// Focuses an element by id on the next frame, once pending DOM updates have landed.
fn focus_by_id(id: String) {
    #[cfg(target_arch = "wasm32")]
    request_animation_frame(move || {
        use wasm_bindgen::JsCast;
        if let Some(el) = web_sys::window()
            .and_then(|w| w.document())
            .and_then(|d| d.get_element_by_id(&id))
            .and_then(|el| el.dyn_into::<web_sys::HtmlElement>().ok())
        {
            let _ = el.focus();
        }
    });
    #[cfg(not(target_arch = "wasm32"))]
    let _ = id;
}

const ZOOM_CLOSE_ID: &str = "manual-zoom-close";

/// Tabbed in-app user manual in Korean and English. Closes via its close button or Escape;
/// while a screenshot is zoomed, Escape only closes the zoom.
#[component]
pub fn ManualModal(open: RwSignal<bool>, on_replay_tutorial: Callback<()>) -> impl IntoView {
    let active = RwSignal::new(0usize);
    let lang = RwSignal::new(read_manual_lang());
    let zoomed = RwSignal::new(None::<ManualImage>);
    let dialog_ref = NodeRef::<leptos::html::Dialog>::new();
    let body_ref = NodeRef::<leptos::html::Div>::new();
    let text = move || lang.get().text();

    Effect::new(move |_| {
        let should_open = open.get();
        if let Some(el) = dialog_ref.get() {
            #[cfg(target_arch = "wasm32")]
            {
                let dialog: &web_sys::HtmlDialogElement = &el;
                if should_open {
                    if !dialog.open() {
                        let _ = dialog.show_modal();
                    }
                } else if dialog.open() {
                    dialog.close();
                }
            }
            #[cfg(not(target_arch = "wasm32"))]
            {
                let _ = (el, should_open);
            }
        }
    });

    let select_tab = move |idx: usize| {
        active.set(idx);
        #[cfg(target_arch = "wasm32")]
        if let Some(body) = body_ref.get_untracked() {
            body.set_scroll_top(0);
        }
    };

    let open_zoom = move |img: ManualImage| {
        zoomed.set(Some(img));
        focus_by_id(ZOOM_CLOSE_ID.to_string());
    };

    let close_zoom = move || {
        if let Some(img) = zoomed.get_untracked() {
            zoomed.set(None);
            focus_by_id(figure_btn_id(img.src));
        }
    };

    view! {
        <dialog
            node_ref=dialog_ref
            class="confirm-dialog manual-dialog"
            lang=move || lang.get().code()
            aria-labelledby="manual-title"
            on:keydown=move |ev| {
                if ev.key() == "Escape" && zoomed.get_untracked().is_some() {
                    ev.prevent_default();
                    ev.stop_propagation();
                    close_zoom();
                }
            }
            // Covers close requests without a keydown here, such as the Android back gesture.
            on:cancel=move |ev: web_sys::Event| {
                if zoomed.get_untracked().is_some() {
                    ev.prevent_default();
                    ev.stop_propagation();
                    close_zoom();
                }
            }
            on:close=move |_| {
                zoomed.set(None);
                open.set(false);
            }
        >
            <div class="manual-content" inert=move || zoomed.get().is_some()>
                <div class="manual-head">
                    <h1 id="manual-title">{move || text().title}</h1>
                    <div class="manual-head-actions">
                        <div
                            class="manual-lang-toggle"
                            role="group"
                            aria-label=move || text().lang_group
                        >
                            {ManualLang::ALL
                                .into_iter()
                                .map(|option| {
                                    view! {
                                        <button
                                            type="button"
                                            lang=option.code()
                                            class=move || if lang.get() == option { "manual-lang-btn active" } else { "manual-lang-btn" }
                                            aria-pressed=move || if lang.get() == option { "true" } else { "false" }
                                            on:click=move |_| {
                                                lang.set(option);
                                                write_manual_lang(option);
                                            }
                                        >
                                            {option.label()}
                                        </button>
                                    }
                                })
                                .collect_view()}
                        </div>
                        <button
                            type="button"
                            class="btn btn-sm"
                            on:click=move |_| on_replay_tutorial.run(())
                        >
                            {move || text().replay_tutorial}
                        </button>
                    </div>
                </div>

                <div class="manual-tabs" role="tablist" aria-label=move || text().topics>
                    {(0..TABS_KO.len())
                        .map(|idx| {
                            view! {
                                <button
                                    id=tab_id(idx)
                                    type="button"
                                    role="tab"
                                    class=move || if active.get() == idx { "manual-tab active" } else { "manual-tab" }
                                    aria-selected=move || if active.get() == idx { "true" } else { "false" }
                                    aria-controls=PANEL_ID
                                    on:click=move |_| select_tab(idx)
                                >
                                    {move || lang.get().tabs()[idx].label}
                                </button>
                            }
                        })
                        .collect_view()}
                </div>

                <div
                    node_ref=body_ref
                    id=PANEL_ID
                    class="manual-body"
                    tabindex="0"
                    role="tabpanel"
                    aria-labelledby=move || tab_id(active.get())
                >
                    {move || {
                        let zoom_label = text().zoom_image;
                        lang.get().tabs()[active.get()]
                            .topics
                            .iter()
                            .map(|topic| {
                                view! {
                                    <section class="manual-topic">
                                        <h2>{topic.heading}</h2>
                                        <ul>
                                            {topic
                                                .points
                                                .iter()
                                                .map(|point| view! { <li>{*point}</li> })
                                                .collect_view()}
                                        </ul>
                                        {topic
                                            .image
                                            .map(|img| {
                                                view! {
                                                    <figure class=if img.portrait { "manual-figure manual-figure-portrait" } else { "manual-figure" }>
                                                        <button
                                                            id=figure_btn_id(img.src)
                                                            type="button"
                                                            class="manual-figure-btn"
                                                            title=zoom_label
                                                            aria-label=format!("{zoom_label}: {}", img.alt)
                                                            on:click=move |_| open_zoom(img)
                                                        >
                                                            <img src=img.src alt=img.alt loading="lazy" />
                                                        </button>
                                                        <figcaption>{img.caption}</figcaption>
                                                    </figure>
                                                }
                                            })}
                                    </section>
                                }
                            })
                            .collect_view()
                    }}
                </div>

                <div class="dialog-actions">
                    <button type="button" class="btn" autofocus on:click=move |_| open.set(false)>
                        {move || text().close}
                    </button>
                </div>
            </div>

            {move || {
                zoomed
                    .get()
                    .map(|img| {
                        view! {
                            <div
                                class="manual-lightbox"
                                role="dialog"
                                aria-modal="true"
                                aria-label=move || text().zoom_image
                                on:click=move |_| close_zoom()
                            >
                                <div class="manual-lightbox-stage">
                                    <img
                                        class=if img.portrait { "manual-lightbox-img portrait" } else { "manual-lightbox-img" }
                                        src=img.src
                                        alt=img.alt
                                        on:click=move |ev| ev.stop_propagation()
                                    />
                                </div>
                                <div class="manual-lightbox-caption">{img.caption}</div>
                                <button
                                    id=ZOOM_CLOSE_ID
                                    type="button"
                                    class="btn btn-sm"
                                    aria-label=move || text().close_zoom
                                    on:click=move |_| close_zoom()
                                >
                                    {move || text().close}
                                </button>
                            </div>
                        }
                    })
            }}
        </dialog>
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeSet;
    use std::path::Path;

    const SCREENSHOTS: [&str; 9] = [
        "/assets/manual/beans.png",
        "/assets/manual/equipment-calibration.png",
        "/assets/manual/flavor-wheel.png",
        "/assets/manual/home.png",
        "/assets/manual/mobile-home.png",
        "/assets/manual/notes.png",
        "/assets/manual/recipes.png",
        "/assets/manual/sync-settings.png",
        "/assets/manual/timer.png",
    ];

    fn images(lang: ManualLang) -> Vec<ManualImage> {
        lang.tabs()
            .iter()
            .flat_map(|tab| tab.topics)
            .filter_map(|topic| topic.image)
            .collect()
    }

    #[test]
    fn korean_and_english_have_the_same_structure() {
        assert_eq!(TABS_KO.len(), TABS_EN.len());
        for (ko, en) in TABS_KO.iter().zip(&TABS_EN) {
            assert_eq!(ko.topics.len(), en.topics.len(), "{}", en.label);
            for (ko, en) in ko.topics.iter().zip(en.topics) {
                assert_eq!(ko.points.len(), en.points.len(), "{}", en.heading);
                assert_eq!(
                    ko.image.map(|img| (img.src, img.portrait)),
                    en.image.map(|img| (img.src, img.portrait)),
                    "{}",
                    en.heading
                );
            }
        }
    }

    #[test]
    fn every_image_exists_on_disk() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR"));
        for img in ManualLang::ALL.into_iter().flat_map(images) {
            assert!(img.src.starts_with("/assets/manual/"), "{}", img.src);
            let path = root.join(img.src.trim_start_matches('/'));
            assert!(path.is_file(), "missing {}", path.display());
            assert!(!img.alt.is_empty() && !img.caption.is_empty());
        }
    }

    #[test]
    fn both_languages_include_all_screenshots_once() {
        for lang in ManualLang::ALL {
            let images = images(lang);
            assert_eq!(images.len(), SCREENSHOTS.len(), "{lang:?}");
            let sources: BTreeSet<_> = images.iter().map(|img| img.src).collect();
            assert_eq!(sources, BTreeSet::from(SCREENSHOTS), "{lang:?}");
        }
    }

    #[test]
    fn language_codes_round_trip_and_default_to_korean() {
        for lang in ManualLang::ALL {
            assert_eq!(ManualLang::from_code(lang.code()), lang);
        }
        assert_eq!(ManualLang::from_code("fr"), ManualLang::Ko);
        assert_eq!(read_manual_lang(), ManualLang::Ko);
    }
}
