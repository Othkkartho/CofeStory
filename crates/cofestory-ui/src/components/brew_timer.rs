use cofestory_core::{BrewStyle, Recipe, SwitchState, format_duration_mmss};
use leptos::prelude::*;
use uuid::Uuid;

/// Interactive pour-by-pour brew timer driven by [`Recipe::cumulative_water_schedule`].
#[component]
pub fn BrewTimerView(
    recipes: RwSignal<Vec<Recipe>>,
    selected_recipe_id: RwSignal<Option<Uuid>>,
    on_create_note_from_brew: Callback<(Uuid, u32)>,
) -> impl IntoView {
    let elapsed_sec = RwSignal::new(0u32);
    let running = RwSignal::new(false);

    #[cfg(target_arch = "wasm32")]
    {
        Effect::new(move |_| {
            if running.get() {
                leptos::task::spawn_local(async move {
                    loop {
                        gloo_timers::future::TimeoutFuture::new(1000).await;
                        if !running.get_untracked() {
                            break;
                        }
                        elapsed_sec.update(|s| *s = s.saturating_add(1));
                    }
                });
            }
        });
    }

    let active_recipe = Memo::new(move |_| {
        let list = recipes.get();
        let selected = selected_recipe_id.get();
        selected
            .and_then(|id| list.iter().find(|r| r.id == id).cloned())
            .or_else(|| list.first().cloned())
    });

    let schedule = Memo::new(move |_| {
        active_recipe
            .get()
            .map(|r| r.cumulative_water_schedule())
            .unwrap_or_default()
    });

    let total_guide_sec = Memo::new(move |_| {
        if let Some(t) = active_recipe.get().and_then(|r| r.total_time_min_sec) {
            return t;
        }
        schedule
            .get()
            .last()
            .map(|p| {
                let wait = if p.interval_sec > 0 {
                    p.interval_sec
                } else {
                    45
                };
                p.start_sec.saturating_add(wait)
            })
            .unwrap_or(180)
    });

    let active_step_idx = Memo::new(move |_| {
        let t = elapsed_sec.get();
        let pts = schedule.get();
        let mut current = 0usize;
        for (idx, pt) in pts.iter().enumerate() {
            if t >= pt.start_sec {
                current = idx;
            }
        }
        current
    });

    view! {
        <section>
            <div class="page-header">
                <div>
                    <h1>"브루잉 타이머"</h1>
                    <p>"차수별 시간, 누적 목표 물량, 교반·스위치·구간 온도 안내를 실시간으로 표시합니다."</p>
                </div>
            </div>

            {move || {
                let list = recipes.get();
                if list.is_empty() {
                    return view! {
                        <div class="empty-state">
                            <p>"먼저 '레시피' 탭에서 고정 레시피를 등록해 주세요."</p>
                        </div>
                    }
                    .into_any();
                }

                let recipe = match active_recipe.get() {
                    Some(r) => r,
                    None => return view! { <div></div> }.into_any(),
                };
                let recipe_id = recipe.id;
                let recipe_style = recipe.brew_style;
                let recipe_ice_g = if recipe_style == BrewStyle::Iced {
                    recipe.ice_g.filter(|&v| v > 0.0)
                } else {
                    None
                };
                let pts = schedule.get();
                let current_idx = active_step_idx.get();
                let current_pt = pts.get(current_idx).cloned();
                let guide_total = total_guide_sec.get().max(1);
                let elapsed = elapsed_sec.get();

                view! {
                    <div class="stack">
                        <div class="card stack">
                            <div class="field">
                                <label for="timer-recipe-select">"사용할 레시피"</label>
                                <select
                                    id="timer-recipe-select"
                                    on:change=move |ev| {
                                        let raw = event_target_value(&ev);
                                        if let Ok(id) = Uuid::parse_str(&raw) {
                                            selected_recipe_id.set(Some(id));
                                            running.set(false);
                                            elapsed_sec.set(0);
                                        }
                                    }
                                >
                                    {list
                                        .into_iter()
                                        .map(|r| {
                                            let is_selected = r.id == recipe_id;
                                            let label = format!(
                                                "[{}] {} ({})",
                                                r.brew_style.label_ko(),
                                                r.name,
                                                r.ref_ratio_formatted()
                                            );
                                            view! {
                                                <option value=r.id.to_string() selected=is_selected>
                                                    {label}
                                                </option>
                                            }
                                        })
                                        .collect_view()}
                                </select>
                            </div>

                            <div class="metric-strip" style="justify-content: center;">
                                <span class=if recipe_style == BrewStyle::Iced {
                                    "metric-chip chip-iced"
                                } else {
                                    "metric-chip chip-hot"
                                }>
                                    {recipe_style.label_ko()}
                                </span>
                                {recipe_ice_g.map(|ice| {
                                    let ice_txt = if (ice - ice.round()).abs() < 1e-6 {
                                        format!("서버에 얼음 {:.0}g 준비", ice.round())
                                    } else {
                                        format!("서버에 얼음 {ice:.1}g 준비")
                                    };
                                    view! {
                                        <span class="metric-chip chip-iced">{ice_txt}</span>
                                    }
                                })}
                            </div>

                            <div class="timer-display">
                                <div class="timer-clock" aria-live="off">
                                    {format_duration_mmss(elapsed)}
                                </div>
                                {current_pt.map(|pt| view! {
                                    <div class="stack" style="gap: 0.45rem; align-items: center;">
                                        <div class="timer-target">
                                            {format!(
                                                "{}차 푸어 · 이번 +{:.0}g · 누적 목표 {:.0}g",
                                                pt.step_order, pt.water_g, pt.cumulative_water_g
                                            )}
                                        </div>
                                        <div class="metric-strip" style="justify-content: center;">
                                            {pt.water_temp_c.map(|t| view! {
                                                <span class="metric-chip warn">{format!("온도 {t:.1}°C")}</span>
                                            })}
                                            {pt.agitate.then(|| view! {
                                                <span class="metric-chip warn">
                                                    {match pt.agitation_note {
                                                        Some(n) => format!("교반: {n}"),
                                                        None => "교반 진행".to_string(),
                                                    }}
                                                </span>
                                            })}
                                            {pt.switch_state.map(|sw| {
                                                let txt = match (sw, pt.switch_open_after_sec) {
                                                    (SwitchState::Closed, Some(open_s)) => format!("스위치 닫힘 ({open_s}초 후 열기)"),
                                                    (SwitchState::Closed, None) => "스위치 닫힘".to_string(),
                                                    (SwitchState::Open, _) => "스위치 열림".to_string(),
                                                };
                                                view! { <span class="metric-chip positive">{txt}</span> }
                                            })}
                                        </div>
                                    </div>
                                })}
                                <progress
                                    class="timer-progress"
                                    max=guide_total.to_string()
                                    value=elapsed.min(guide_total).to_string()
                                >
                                    {format!("{elapsed} / {guide_total}초")}
                                </progress>
                            </div>

                            <div class="row" style="justify-content: center;">
                                <button
                                    type="button"
                                    class="btn btn-primary"
                                    on:click=move |_| running.update(|v| *v = !*v)
                                >
                                    {move || if running.get() { "일시정지" } else if elapsed_sec.get() > 0 { "계속하기" } else { "시작" }}
                                </button>
                                <button
                                    type="button"
                                    class="btn"
                                    on:click=move |_| {
                                        running.set(false);
                                        elapsed_sec.set(0);
                                    }
                                >
                                    "초기화"
                                </button>
                                <button
                                    type="button"
                                    class="btn"
                                    on:click=move |_| {
                                        running.set(false);
                                        on_create_note_from_brew.run((recipe_id, elapsed_sec.get_untracked()));
                                    }
                                >
                                    "이 추출로 브루잉 노트 작성 →"
                                </button>
                            </div>
                        </div>

                        <div class="card stack">
                            <h2 class="card-title">"차수별 가이드"</h2>
                            <ol class="step-list">
                                {pts.clone().into_iter().enumerate().map(|(idx, pt)| {
                                    let total_steps = pts.len();
                                    let is_active = idx == current_idx && elapsed > 0;
                                    let is_done = idx < current_idx;
                                    let cls = if is_active {
                                        "step-item active"
                                    } else if is_done {
                                        "step-item done"
                                    } else {
                                        "step-item"
                                    };
                                    let wait_cue = if idx + 1 < total_steps {
                                        Some(format!("다음 차수까지 {}초", pt.interval_sec))
                                    } else if pt.interval_sec > 0 {
                                        Some(format!("완료까지 {}초 대기", pt.interval_sec))
                                    } else {
                                        None
                                    };
                                    view! {
                                        <li class=cls>
                                            <div class="stack" style="gap: 0.25rem;">
                                                <span>
                                                    {format!("{}차 · 시작 {}", pt.step_order, format_duration_mmss(pt.start_sec))}
                                                </span>
                                                <div class="metric-strip">
                                                    {wait_cue.map(|c| view! { <span class="metric-chip">{c}</span> })}
                                                    {pt.water_temp_c.map(|t| view! { <span class="metric-chip warn">{format!("{t:.1}°C")}</span> })}
                                                    {pt.agitate.then(|| view! {
                                                        <span class="metric-chip warn">
                                                            {pt.agitation_note.clone().map(|n| format!("교반: {n}")).unwrap_or_else(|| "교반".to_string())}
                                                        </span>
                                                    })}
                                                    {pt.switch_state.map(|sw| {
                                                        let txt = match (sw, pt.switch_open_after_sec) {
                                                            (SwitchState::Closed, Some(open_s)) => format!("닫힘→{} 열기", format_duration_mmss(pt.start_sec + open_s)),
                                                            (SwitchState::Closed, None) => "닫힘".to_string(),
                                                            (SwitchState::Open, _) => "열림".to_string(),
                                                        };
                                                        view! { <span class="metric-chip positive">{txt}</span> }
                                                    })}
                                                </div>
                                            </div>
                                            <span>
                                                {format!("+{:.1}g → 누적 {:.1}g", pt.water_g, pt.cumulative_water_g)}
                                            </span>
                                        </li>
                                    }
                                }).collect_view()}
                            </ol>
                        </div>
                    </div>
                }
                .into_any()
            }}
        </section>
    }
}
