use leptos::prelude::*;

struct TutorialStep {
    title: &'static str,
    points: &'static [&'static str],
}

const STEPS: [TutorialStep; 5] = [
    TutorialStep {
        title: "CofeStory 시작하기",
        points: &[
            "홈 화면에서 모든 기능으로 바로 이동할 수 있습니다.",
            "메뉴는 브루잉 / 관리 / 유틸 / 설정으로 나뉩니다.",
            "? 버튼을 누르면 언제든 매뉴얼을 볼 수 있습니다.",
        ],
    },
    TutorialStep {
        title: "기물 · 원두 등록",
        points: &[
            "그라인더 클릭↔마이크론을 캘리브레이션하세요. 소수점도 지원합니다.",
            "원두를 등록하면 #번호가 자동으로 붙습니다.",
            "자동 번호는 설정에서 끌 수 있습니다.",
        ],
    },
    TutorialStep {
        title: "레시피 · 타이머",
        points: &[
            "레시피에는 원두량, 물량, 차수처럼 고정된 값을 적습니다.",
            "타이머가 푸어와 스위치를 2트랙으로 실시간 안내합니다.",
        ],
    },
    TutorialStep {
        title: "브루잉 노트",
        points: &[
            "분쇄도, 온도, 수율(TDS/EY)처럼 매번 달라지는 값을 기록합니다.",
            "기존 (100점) 또는 CoE 방식으로 평가하고 차트로 확인하세요.",
        ],
    },
    TutorialStep {
        title: "동기화 · AI · 자동 갱신",
        points: &[
            "설정에서 클라우드 동기화와 JSON 백업/복원을 할 수 있습니다.",
            "MCP/AI를 연결해 기록을 조회하고 관리하세요.",
            "외부에서 바뀐 내용은 F5 없이 자동으로 반영됩니다.",
        ],
    },
];

const LAST_STEP: usize = STEPS.len() - 1;

/// First-visit onboarding. Closes only through "건너뛰기" or "시작하기", both of which
/// run `on_finish`; the parent is responsible for clearing `open`.
#[component]
pub fn TutorialModal(open: RwSignal<bool>, on_finish: Callback<()>) -> impl IntoView {
    let step = RwSignal::new(0usize);
    let was_open = RwSignal::new(false);
    let dialog_ref = NodeRef::<leptos::html::Dialog>::new();

    Effect::new(move |_| {
        let should_open = open.get();
        // `open.set(true)` notifies even when already open; only a real opening restarts the steps.
        if should_open && !was_open.get_untracked() {
            step.set(0);
        }
        was_open.set(should_open);
        if let Some(el) = dialog_ref.get() {
            #[cfg(target_arch = "wasm32")]
            {
                let dialog: &web_sys::HtmlDialogElement = &el;
                let _ = dialog.set_attribute("closedby", "none");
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
                let _ = el;
            }
        }
    });

    // Browsers without `closedby` may force-close on repeated Escape presses; show it again.
    let handle_close = move |_| {
        #[cfg(target_arch = "wasm32")]
        if open.get_untracked()
            && let Some(el) = dialog_ref.get_untracked()
        {
            let dialog: &web_sys::HtmlDialogElement = &el;
            if !dialog.open() {
                let _ = dialog.show_modal();
            }
        }
    };

    view! {
        <dialog
            node_ref=dialog_ref
            class="confirm-dialog tutorial-dialog"
            aria-labelledby="tutorial-title"
            on:cancel=move |ev: leptos::ev::Event| ev.prevent_default()
            on:close=handle_close
        >
            <div class="tutorial-head">
                <span class="tutorial-counter">
                    {move || format!("{} / {}", step.get() + 1, STEPS.len())}
                </span>
                <button
                    id="btn-tutorial-skip"
                    type="button"
                    class="btn btn-sm"
                    on:click=move |_| on_finish.run(())
                >
                    "건너뛰기"
                </button>
            </div>

            <div class="tutorial-body" aria-live="polite">
                <h1 id="tutorial-title">{move || STEPS[step.get()].title}</h1>
                <ul class="tutorial-points">
                    {move || {
                        STEPS[step.get()]
                            .points
                            .iter()
                            .map(|point| view! { <li>{*point}</li> })
                            .collect_view()
                    }}
                </ul>
            </div>

            <div class="tutorial-dots" role="group" aria-label="튜토리얼 단계">
                {STEPS
                    .iter()
                    .enumerate()
                    .map(|(idx, item)| {
                        view! {
                            <button
                                type="button"
                                class=move || if step.get() == idx { "tutorial-dot active" } else { "tutorial-dot" }
                                aria-label=format!("{}단계: {}", idx + 1, item.title)
                                aria-current=move || if step.get() == idx { Some("step") } else { None }
                                on:click=move |_| step.set(idx)
                            ></button>
                        }
                    })
                    .collect_view()}
            </div>

            <div class="dialog-actions tutorial-actions">
                <button
                    id="btn-tutorial-prev"
                    type="button"
                    class="btn"
                    disabled=move || step.get() == 0
                    on:click=move |_| step.update(|s| *s = s.saturating_sub(1))
                >
                    "이전"
                </button>
                <button
                    id="btn-tutorial-next"
                    type="button"
                    class="btn btn-primary"
                    autofocus
                    on:click=move |_| {
                        if step.get_untracked() >= LAST_STEP {
                            on_finish.run(());
                        } else {
                            step.update(|s| *s += 1);
                        }
                    }
                >
                    {move || if step.get() >= LAST_STEP { "시작하기" } else { "다음" }}
                </button>
            </div>
        </dialog>
    }
}
