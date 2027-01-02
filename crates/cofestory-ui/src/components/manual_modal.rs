use leptos::prelude::*;

struct ManualTopic {
    heading: &'static str,
    points: &'static [&'static str],
}

struct ManualTab {
    label: &'static str,
    topics: &'static [ManualTopic],
}

const TABS: [ManualTab; 5] = [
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
            },
            ManualTopic {
                heading: "모바일 접속",
                points: &[
                    "PC와 같은 Wi-Fi에 연결합니다.",
                    "모바일 브라우저에서 http://<PC의 IP>:3000을 엽니다.",
                    "연결되지 않으면 PC 방화벽에서 3000번 포트를 허용하세요.",
                ],
            },
            ManualTopic {
                heading: "메뉴 구성",
                points: &[
                    "브루잉: 레시피, 타이머, 브루잉 노트",
                    "관리: 원두, 기물",
                    "유틸: 플레이버 휠, 커피 품종, AI 어시스턴트",
                ],
            },
            ManualTopic {
                heading: "실시간 자동 갱신",
                points: &["다른 기기나 AI가 바꾼 내용도 F5 없이 자동으로 반영됩니다."],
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
            },
            ManualTopic {
                heading: "타이머",
                points: &[
                    "푸어 트랙은 붓는 구간과 기다리는 구간을 보여줍니다.",
                    "스위치 트랙은 열고 닫을 시점을 보여줍니다.",
                    "트랙 아래 눈금에서 차수별 시작·푸어 완료·밸브 전환 시각을 확인합니다.",
                    "바리에이션 재료는 준비 단계와 완성 단계에 표시됩니다.",
                    "추출이 끝나면 바로 브루잉 노트를 작성할 수 있습니다.",
                ],
            },
            ManualTopic {
                heading: "브루잉 노트",
                points: &[
                    "분쇄도, 온도, 시간처럼 매번 달라지는 값을 기록합니다.",
                    "추출량과 TDS를 입력하면 수율(EY)이 자동 계산됩니다.",
                    "평가 방식은 기존 (100점)과 CoE 중에서 고릅니다.",
                ],
            },
        ],
    },
    ManualTab {
        label: "기물 · 원두",
        topics: &[
            ManualTopic {
                heading: "기물",
                points: &[
                    "그라인더, 드리퍼, 필터를 등록해 레시피와 노트에서 선택합니다.",
                    "그라인더 클릭↔마이크론 값은 양방향으로 환산되며 소수점 클릭도 지원합니다.",
                ],
            },
            ManualTopic {
                heading: "원두 #번호",
                points: &[
                    "원두를 등록하면 #1, #2처럼 번호가 자동으로 붙습니다.",
                    "원두를 삭제해도 그 번호는 다시 쓰이지 않습니다.",
                    "설정에서 자동 번호를 켜고 끌 수 있습니다.",
                ],
            },
            ManualTopic {
                heading: "로스터리",
                points: &["원두에 로스팅 업체를 입력하면 로스터리 목록에 자동 등록됩니다."],
            },
        ],
    },
    ManualTab {
        label: "유틸 · AI",
        topics: &[
            ManualTopic {
                heading: "플레이버 휠",
                points: &["향미를 누르면 WCR 향미 사전(85개)의 설명을 볼 수 있습니다."],
            },
            ManualTopic {
                heading: "커피 품종",
                points: &["WCR 자료를 바탕으로 한 품종 계통도를 살펴볼 수 있습니다."],
            },
            ManualTopic {
                heading: "AI 어시스턴트 · MCP",
                points: &[
                    "설정에서 AI 제공자를 연결하면 내 기록을 바탕으로 대화할 수 있습니다.",
                    "Claude Desktop 같은 외부 앱은 MCP로 연결합니다.",
                    "\"#3 원두 알려줘\"처럼 번호로 원두를 조회할 수 있습니다.",
                    "읽기 전용 모드를 켜면 AI가 기록을 만들거나 수정할 수 없습니다.",
                ],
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
            },
            ManualTopic {
                heading: "동기화 시점",
                points: &["수동, 저장할 때, 종료할 때 중에서 설정에서 고릅니다."],
            },
            ManualTopic {
                heading: "JSON 백업",
                points: &[
                    "설정에서 전체 데이터를 JSON 파일로 내보냅니다.",
                    "가져올 때는 기존 데이터와 병합하거나 전체를 교체할 수 있습니다.",
                ],
            },
        ],
    },
];

const PANEL_ID: &str = "manual-panel";

fn tab_id(idx: usize) -> String {
    format!("manual-tab-{idx}")
}

/// Tabbed in-app user manual. Closes via "닫기" or Escape.
#[component]
pub fn ManualModal(open: RwSignal<bool>, on_replay_tutorial: Callback<()>) -> impl IntoView {
    let active = RwSignal::new(0usize);
    let dialog_ref = NodeRef::<leptos::html::Dialog>::new();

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

    view! {
        <dialog
            node_ref=dialog_ref
            class="confirm-dialog manual-dialog"
            aria-labelledby="manual-title"
            on:close=move |_| open.set(false)
        >
            <div class="manual-head">
                <h1 id="manual-title">"사용 매뉴얼"</h1>
                <button
                    type="button"
                    class="btn btn-sm"
                    on:click=move |_| on_replay_tutorial.run(())
                >
                    "튜토리얼 다시 보기"
                </button>
            </div>

            <div class="manual-tabs" role="tablist" aria-label="매뉴얼 주제">
                {TABS
                    .iter()
                    .enumerate()
                    .map(|(idx, tab)| {
                        view! {
                            <button
                                id=tab_id(idx)
                                type="button"
                                role="tab"
                                class=move || if active.get() == idx { "manual-tab active" } else { "manual-tab" }
                                aria-selected=move || if active.get() == idx { "true" } else { "false" }
                                aria-controls=PANEL_ID
                                on:click=move |_| active.set(idx)
                            >
                                {tab.label}
                            </button>
                        }
                    })
                    .collect_view()}
            </div>

            <div
                id=PANEL_ID
                class="manual-body"
                tabindex="0"
                role="tabpanel"
                aria-labelledby=move || tab_id(active.get())
            >
                {move || {
                    TABS[active.get()]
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
                                </section>
                            }
                        })
                        .collect_view()
                }}
            </div>

            <div class="dialog-actions">
                <button type="button" class="btn" autofocus on:click=move |_| open.set(false)>
                    "닫기"
                </button>
            </div>
        </dialog>
    }
}
