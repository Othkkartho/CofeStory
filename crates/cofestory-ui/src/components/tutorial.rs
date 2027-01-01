use leptos::prelude::*;

struct TutorialStep {
    title: &'static str,
    body: &'static str,
    /// `data-tour` values in order of preference: desktop control first, then mobile.
    targets: [&'static str; 2],
}

const STEPS: [TutorialStep; 5] = [
    TutorialStep {
        title: "브루잉",
        body: "레시피 작성, 2트랙 푸어 타이머, 브루잉 노트(수율·기존 100점/CoE 평가)까지 한곳에서 관리합니다.",
        targets: ["nav-brewing", "mobile-nav-brewing"],
    },
    TutorialStep {
        title: "관리 (기물 · 원두)",
        body: "그라인더 소수점 클릭↔마이크론 변환과 원두 #번호 자동 아카이빙을 사용할 수 있습니다.",
        targets: ["nav-manage", "mobile-nav-manage"],
    },
    TutorialStep {
        title: "유틸 (휠 · 품종 · AI)",
        body: "플레이버 휠(WCR 향미 사전), 커피 품종 계통도, AI 어시스턴트를 바로 활용할 수 있습니다.",
        targets: ["nav-util", "mobile-nav-util"],
    },
    TutorialStep {
        title: "설정",
        body: "테마, 원두 번호 아카이빙, 통합 클라우드 동기화, JSON 백업, AI·MCP 연동을 설정합니다. 외부 변경은 F5 없이 자동 반영됩니다.",
        targets: ["nav-settings", "mobile-nav-settings"],
    },
    TutorialStep {
        title: "도움말 · 매뉴얼",
        body: "사용 매뉴얼을 언제든 확인할 수 있고, 여기서 튜토리얼을 다시 볼 수 있습니다.",
        targets: ["help-btn", "mobile-help-btn"],
    },
];

const LAST_STEP: usize = STEPS.len() - 1;

/// Sidebar breakpoint, matching the `max-width: 820px` media queries in `main.css`.
const MOBILE_MAX_WIDTH: f64 = 820.0;
const SPOT_PADDING: f64 = 6.0;
const SPOT_EDGE: f64 = 2.0;
const BUBBLE_GAP: f64 = 16.0;
const BUBBLE_EDGE: f64 = 12.0;
const ARROW_EDGE: f64 = 22.0;
/// Used until the bubble is in the DOM and can be measured.
const ESTIMATED_BUBBLE: Size = Size {
    width: 336.0,
    height: 250.0,
};

#[derive(Clone, Copy, Debug, PartialEq)]
struct Size {
    width: f64,
    height: f64,
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct Box2d {
    left: f64,
    top: f64,
    width: f64,
    height: f64,
}

impl Box2d {
    fn right(self) -> f64 {
        self.left + self.width
    }

    fn bottom(self) -> f64 {
        self.top + self.height
    }
}

/// Side of the target the bubble sits on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Placement {
    Right,
    Top,
    Bottom,
}

impl Placement {
    const fn as_str(self) -> &'static str {
        match self {
            Self::Right => "right",
            Self::Top => "top",
            Self::Bottom => "bottom",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct Anchored {
    spot: Box2d,
    placement: Placement,
    left: f64,
    top: f64,
    arrow_pos: f64,
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum TourLayout {
    Anchored(Anchored),
    /// No visible target: the bubble is centered over a plain backdrop.
    Centered,
}

impl TourLayout {
    fn anchored(self) -> Option<Anchored> {
        match self {
            Self::Anchored(anchored) => Some(anchored),
            Self::Centered => None,
        }
    }
}

/// Like `f64::clamp`, but `min` wins (instead of panicking) when the range is empty.
fn clamp_to(value: f64, min: f64, max: f64) -> f64 {
    value.min(max).max(min)
}

fn place_bubble(target: Box2d, viewport: Size, bubble: Size) -> Anchored {
    let spot_left = (target.left - SPOT_PADDING).max(SPOT_EDGE);
    let spot_top = (target.top - SPOT_PADDING).max(SPOT_EDGE);
    let spot_right = (target.right() + SPOT_PADDING).min(viewport.width - SPOT_EDGE);
    let spot_bottom = (target.bottom() + SPOT_PADDING).min(viewport.height - SPOT_EDGE);
    let spot = Box2d {
        left: spot_left,
        top: spot_top,
        width: (spot_right - spot_left).max(0.0),
        height: (spot_bottom - spot_top).max(0.0),
    };

    let placement = if viewport.width > MOBILE_MAX_WIDTH && target.left < 260.0 {
        Placement::Right
    } else if target.bottom() > viewport.height - 120.0 {
        Placement::Top
    } else if target.top < 120.0 || target.top < viewport.height / 2.0 {
        Placement::Bottom
    } else {
        Placement::Top
    };

    let center_x = target.left + target.width / 2.0;
    let center_y = target.top + target.height / 2.0;
    let max_left = viewport.width - bubble.width - BUBBLE_EDGE;
    let max_top = viewport.height - bubble.height - BUBBLE_EDGE;

    let (left, top) = match placement {
        Placement::Right => (spot.right() + BUBBLE_GAP, center_y - bubble.height / 2.0),
        Placement::Top => (
            center_x - bubble.width / 2.0,
            spot.top - BUBBLE_GAP - bubble.height,
        ),
        Placement::Bottom => (center_x - bubble.width / 2.0, spot.bottom() + BUBBLE_GAP),
    };
    let left = clamp_to(left, BUBBLE_EDGE, max_left);
    let top = clamp_to(top, BUBBLE_EDGE, max_top);

    let arrow_pos = match placement {
        Placement::Right => clamp_to(center_y - top, ARROW_EDGE, bubble.height - ARROW_EDGE),
        Placement::Top | Placement::Bottom => {
            clamp_to(center_x - left, ARROW_EDGE, bubble.width - ARROW_EDGE)
        }
    };

    Anchored {
        spot,
        placement,
        left,
        top,
        arrow_pos,
    }
}

fn element_box(el: &web_sys::Element) -> Box2d {
    let rect = el.get_bounding_client_rect();
    Box2d {
        left: rect.left(),
        top: rect.top(),
        width: rect.width(),
        height: rect.height(),
    }
}

fn viewport_size() -> Option<Size> {
    let window = web_sys::window()?;
    Some(Size {
        width: window.inner_width().ok()?.as_f64()?,
        height: window.inner_height().ok()?.as_f64()?,
    })
}

/// First of the step's targets that is actually displayed.
fn find_target(step: &TutorialStep) -> Option<web_sys::Element> {
    let document = web_sys::window()?.document()?;
    step.targets.iter().find_map(|name| {
        let el = document
            .query_selector(&format!("[data-tour=\"{name}\"]"))
            .ok()??;
        let rect = element_box(&el);
        (rect.width > 0.0 && rect.height > 0.0).then_some(el)
    })
}

fn measure_layout(step: &TutorialStep, bubble: Size) -> TourLayout {
    match (find_target(step), viewport_size()) {
        (Some(el), Some(viewport)) => {
            TourLayout::Anchored(place_bubble(element_box(&el), viewport, bubble))
        }
        _ => TourLayout::Centered,
    }
}

fn scroll_target_into_view(step: &TutorialStep) {
    let (Some(el), Some(viewport)) = (find_target(step), viewport_size()) else {
        return;
    };
    let rect = element_box(&el);
    if rect.top < 0.0 {
        el.scroll_into_view_with_bool(true);
    } else if rect.bottom() > viewport.height {
        el.scroll_into_view_with_bool(false);
    }
}

fn active_element() -> Option<web_sys::Element> {
    web_sys::window()?.document()?.active_element()
}

/// Coachmark tour that spotlights the real navigation controls. Closes only through
/// "건너뛰기" or "시작하기", both of which run `on_finish`; the parent is responsible
/// for clearing `open`.
#[component]
pub fn TutorialModal(open: RwSignal<bool>, on_finish: Callback<()>) -> impl IntoView {
    let step = RwSignal::new(0usize);
    let was_open = RwSignal::new(false);
    let layout = RwSignal::new(None::<TourLayout>);
    let bubble_ref = NodeRef::<leptos::html::Div>::new();
    let next_ref = NodeRef::<leptos::html::Button>::new();
    let return_focus = StoredValue::new_local(None::<web_sys::HtmlElement>);

    let reposition = move || {
        if !open.get_untracked() {
            return;
        }
        let bubble = bubble_ref
            .get_untracked()
            .map(|el| element_box(&el))
            .filter(|rect| rect.width > 0.0 && rect.height > 0.0)
            .map_or(ESTIMATED_BUBBLE, |rect| Size {
                width: rect.width,
                height: rect.height,
            });
        let next = measure_layout(&STEPS[step.get_untracked()], bubble);
        if layout.get_untracked() != Some(next) {
            layout.set(Some(next));
        }
    };

    // Keeps keyboard focus in the bubble, e.g. when "이전" gets disabled while focused.
    let ensure_focus = move || {
        use wasm_bindgen::JsCast;

        let (Some(bubble), Some(next_btn)) = (bubble_ref.get_untracked(), next_ref.get_untracked())
        else {
            return;
        };
        let active = active_element();
        let is_usable =
            |el: &web_sys::Element| bubble.contains(Some(el)) && !el.has_attribute("disabled");
        if active.as_ref().is_some_and(is_usable) {
            return;
        }
        if return_focus.with_value(Option::is_none) {
            return_focus.set_value(active.and_then(|el| el.dyn_into().ok()));
        }
        let _ = next_btn.focus();
    };

    Effect::new(move |_| {
        let is_open = open.get();
        // `open.set(true)` notifies even when already open; only a real opening restarts the steps.
        if is_open && !was_open.get_untracked() {
            step.set(0);
        }
        was_open.set(is_open);
    });

    Effect::new(move |_| {
        let current = step.get();
        if !open.get() {
            if layout.get_untracked().is_some() {
                layout.set(None);
            }
            if let Some(el) = return_focus.try_update_value(Option::take).flatten() {
                let _ = el.focus();
            }
            return;
        }
        scroll_target_into_view(&STEPS[current]);
        reposition();
        // The bubble height depends on the step text, so place it again once rendered.
        request_animation_frame(move || {
            if open.get_untracked() {
                reposition();
                ensure_focus();
            }
        });
    });

    let on_resize = window_event_listener(leptos::ev::resize, move |_| reposition());
    let on_scroll = window_event_listener(leptos::ev::scroll, move |_| reposition());
    on_cleanup(move || {
        on_resize.remove();
        on_scroll.remove();
    });

    // The page behind stays in the tab order, so wrap Tab around the bubble's buttons.
    let trap_tab = move |ev: web_sys::KeyboardEvent| {
        use wasm_bindgen::JsCast;

        if ev.key() != "Tab" {
            return;
        }
        let (Some(bubble), Some(last)) = (bubble_ref.get_untracked(), next_ref.get_untracked())
        else {
            return;
        };
        let bubble: &web_sys::Element = &bubble;
        let last: &web_sys::HtmlElement = &last;
        let Some(first) = bubble
            .query_selector("button:not([disabled])")
            .ok()
            .flatten()
            .and_then(|el| el.dyn_into::<web_sys::HtmlElement>().ok())
        else {
            return;
        };
        let Some(active) = active_element() else {
            return;
        };
        let active: &web_sys::Element = &active;
        let wrap_to = if ev.shift_key() {
            (active.is_same_node(Some(bubble)) || active.is_same_node(Some(&first))).then_some(last)
        } else {
            active.is_same_node(Some(last)).then_some(&first)
        };
        if let Some(el) = wrap_to {
            ev.prevent_default();
            let _ = el.focus();
        }
    };

    let is_shown = Memo::new(move |_| open.get() && layout.with(Option::is_some));
    let anchored = Memo::new(move |_| layout.get().and_then(TourLayout::anchored));
    let has_target = Memo::new(move |_| anchored.with(Option::is_some));

    let spot_style = move || {
        anchored.get().map(|a| {
            format!(
                "left: {:.1}px; top: {:.1}px; width: {:.1}px; height: {:.1}px;",
                a.spot.left, a.spot.top, a.spot.width, a.spot.height
            )
        })
    };
    let bubble_style = move || {
        anchored.get().map(|a| {
            format!(
                "left: {:.1}px; top: {:.1}px; --arrow-pos: {:.1}px;",
                a.left, a.top, a.arrow_pos
            )
        })
    };

    view! {
        <Show when=move || is_shown.get()>
            <div
                class="tour-layer"
                role="dialog"
                aria-modal="true"
                aria-labelledby="tutorial-title"
                on:keydown=trap_tab
            >
                // Preventing mousedown keeps focus in the bubble when the page behind is clicked.
                <div
                    class=move || if has_target.get() { "tour-blocker" } else { "tour-blocker tour-backdrop" }
                    on:mousedown=move |ev| ev.prevent_default()
                ></div>
                <Show when=move || has_target.get()>
                    <div class="tour-spotlight" aria-hidden="true" style=spot_style></div>
                </Show>
                <div
                    node_ref=bubble_ref
                    class="tour-bubble"
                    tabindex="-1"
                    data-placement=move || anchored.get().map_or("center", |a| a.placement.as_str())
                    style=bubble_style
                >
                    <span class="tour-arrow" aria-hidden="true"></span>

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
                        <h2 id="tutorial-title">{move || STEPS[step.get()].title}</h2>
                        <p>{move || STEPS[step.get()].body}</p>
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
                            node_ref=next_ref
                            type="button"
                            class="btn btn-primary"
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
                </div>
            </div>
        </Show>
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const BUBBLE: Size = Size {
        width: 336.0,
        height: 250.0,
    };
    const DESKTOP: Size = Size {
        width: 1280.0,
        height: 800.0,
    };
    const MOBILE: Size = Size {
        width: 390.0,
        height: 844.0,
    };

    fn rect(left: f64, top: f64, width: f64, height: f64) -> Box2d {
        Box2d {
            left,
            top,
            width,
            height,
        }
    }

    #[test]
    fn sidebar_target_puts_bubble_on_the_right() {
        let a = place_bubble(rect(16.0, 300.0, 215.0, 44.0), DESKTOP, BUBBLE);
        assert_eq!(a.placement, Placement::Right);
        assert_eq!(a.spot, rect(10.0, 294.0, 227.0, 56.0));
        assert_eq!(a.left, 253.0);
        assert_eq!(a.top + a.arrow_pos, 322.0);
    }

    #[test]
    fn sidebar_footer_target_keeps_bubble_in_viewport() {
        let a = place_bubble(rect(28.0, 710.0, 191.0, 36.0), DESKTOP, BUBBLE);
        assert_eq!(a.top, 538.0);
        assert_eq!(a.top + a.arrow_pos, 728.0);
    }

    #[test]
    fn bottom_nav_target_puts_bubble_above() {
        let a = place_bubble(rect(309.0, 786.0, 73.0, 52.0), MOBILE, BUBBLE);
        assert_eq!(a.placement, Placement::Top);
        assert_eq!(a.left, 42.0);
        assert_eq!(a.top + BUBBLE.height + BUBBLE_GAP, a.spot.top);
        assert_eq!(a.left + a.arrow_pos, 345.5);
        assert!(a.spot.bottom() <= MOBILE.height - SPOT_EDGE);
    }

    #[test]
    fn topbar_target_puts_bubble_below() {
        let a = place_bubble(rect(334.0, 8.0, 40.0, 40.0), MOBILE, BUBBLE);
        assert_eq!(a.placement, Placement::Bottom);
        assert_eq!(a.top, 70.0);
        assert_eq!(a.left + a.arrow_pos, 354.0);
    }

    #[test]
    fn viewport_smaller_than_bubble_does_not_panic() {
        let tiny = Size {
            width: 200.0,
            height: 150.0,
        };
        let a = place_bubble(rect(0.0, 100.0, 40.0, 40.0), tiny, BUBBLE);
        assert_eq!((a.left, a.top), (BUBBLE_EDGE, BUBBLE_EDGE));
    }
}
