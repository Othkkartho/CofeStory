use cofestory_core::{BrewPhase, BrewStyle, Recipe, SwitchState, format_duration_mmss};
use leptos::prelude::*;
use uuid::Uuid;

fn fmt_num(v: f64) -> String {
    if (v - v.round()).abs() < 1e-6 {
        format!("{:.0}", v.round())
    } else {
        format!("{v:.1}")
    }
}

/// Interactive synchronized 2-track brew timer driven by [`Recipe::build_timer_plan`].
///
/// - Row 1: Drip timeline (Blue = Pour when flow rate is defined, Orange = Wait).
/// - Row 2 (for switch/immersion recipes): Switch valve timeline (Closed/Immersion vs Open/Percolation),
///   paired with a 10-second pre-transition alert countdown anchored to the single master clock.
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

    let timer_plan = Memo::new(move |_| active_recipe.get().map(|r| r.build_timer_plan()));

    view! {
        <section>
            <div class="page-header">
                <div>
                    <h1>"브루잉 타이머"</h1>
                    <p>"푸어(파랑)·대기(주황), 푸어 방식, 스위치 개폐 타임라인 및 10초 전 알림을 단일 시계 기준으로 안내합니다."</p>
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

                let Some(recipe) = active_recipe.get() else {
                    return view! { <div></div> }.into_any();
                };
                let Some(plan) = timer_plan.get() else {
                    return view! { <div></div> }.into_any();
                };
                let recipe_id = recipe.id;
                let recipe_style = recipe.brew_style;
                let recipe_ice_g = (recipe_style == BrewStyle::Iced)
                    .then_some(recipe.ice_g)
                    .flatten()
                    .filter(|&v| v > 0.0);
                let water_rec = recipe.water_recommendation.as_ref().map(|w| w.formatted());
                let pts = schedule.get();
                let total_dur = plan.total_duration_sec.max(1);
                let elapsed = elapsed_sec.get();
                let playhead_pct = (f64::from(elapsed.min(total_dur)) / f64::from(total_dur) * 100.0).clamp(0.0, 100.0);

                let current_seg = plan.current_segment(elapsed).cloned();
                let next_seg = plan.next_segment(elapsed).cloned();
                let current_sw = plan.current_switch_state(elapsed);
                let switch_alert = plan.upcoming_switch_alert(elapsed, 10);

                let hero_cls = match current_seg.as_ref().map(|s| s.phase) {
                    Some(BrewPhase::Pour) => "timer-display timer-hero-pour",
                    Some(BrewPhase::Wait) => "timer-display timer-hero-wait",
                    _ => "timer-display",
                };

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
                                                "[{}] {} — {}",
                                                r.brew_style.label_ko(),
                                                r.name,
                                                r.dripper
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
                                {recipe_ice_g.map(|ice| view! {
                                    <span class="metric-chip chip-iced">{format!("서버에 얼음 {}g 준비", fmt_num(ice))}</span>
                                })}
                                {water_rec.map(|wr| view! {
                                    <span class="metric-chip">{format!("물: {wr}")}</span>
                                })}
                                {plan.has_flow_rates.then(|| view! {
                                    <span class="metric-chip timer-chip-pour">"파랑: 푸어"</span>
                                    <span class="metric-chip timer-chip-wait">"주황: 대기"</span>
                                })}
                            </div>

                            {switch_alert.map(|alert| {
                                let action_txt = match alert.target_state {
                                    SwitchState::Open => "스위치 열기",
                                    SwitchState::Closed => "스위치 닫기",
                                };
                                let cls = if alert.target_state == SwitchState::Open {
                                    "timer-switch-alert alert-open"
                                } else {
                                    "timer-switch-alert alert-closed"
                                };
                                view! {
                                    <div class=cls role="status" aria-live="assertive">
                                        <strong>{format!("⏰ {}초 후 {action_txt}!", alert.seconds_remaining)}</strong>
                                        <span>{format!("목표 시각 {}", format_duration_mmss(alert.at_sec))}</span>
                                    </div>
                                }
                            })}

                            <div class=hero_cls>
                                <div class="row" style="justify-content: center; flex-wrap: wrap; gap: 0.45rem;">
                                    {current_seg.as_ref().map(|seg| {
                                        let badge_cls = match seg.phase {
                                            BrewPhase::Pour => "timer-phase-badge phase-pour",
                                            BrewPhase::Wait => "timer-phase-badge phase-wait",
                                            BrewPhase::Step => "timer-phase-badge phase-step",
                                        };
                                        view! {
                                            <span class=badge_cls>
                                                {format!("{}차 · {}", seg.step_order, seg.phase.label_ko())}
                                            </span>
                                        }
                                    })}
                                    {current_seg.as_ref().and_then(|s| s.pour_method).map(|m| view! {
                                        <span class="timer-method-badge">{m.label_ko()}</span>
                                    })}
                                    {current_sw.map(|sw| {
                                        let sw_cls = if sw == SwitchState::Closed {
                                            "timer-switch-pill closed"
                                        } else {
                                            "timer-switch-pill open"
                                        };
                                        let sw_txt = if sw == SwitchState::Closed {
                                            "밸브 닫힘 (침지 중)"
                                        } else {
                                            "밸브 열림 (투과 중)"
                                        };
                                        view! { <span class=sw_cls>{sw_txt}</span> }
                                    })}
                                </div>

                                <div class="timer-clock" aria-live="off">
                                    {format_duration_mmss(elapsed)}
                                </div>

                                {current_seg.map(|seg| {
                                    let remain_in_seg = seg.end_sec.saturating_sub(elapsed);
                                    view! {
                                        <div class="stack" style="gap: 0.35rem; align-items: center;">
                                            <div class="timer-target">
                                                {format!(
                                                    "이번 +{}g · 누적 목표 {}g · 현재 구간 남은 시간 {}초",
                                                    fmt_num(seg.water_g),
                                                    fmt_num(seg.cumulative_water_g),
                                                    remain_in_seg
                                                )}
                                            </div>
                                            <div class="metric-strip" style="justify-content: center;">
                                                {seg.flow_rate_g_per_sec.map(|fr| view! {
                                                    <span class="metric-chip timer-chip-pour">{format!("권장 유속 {}g/s", fmt_num(fr))}</span>
                                                })}
                                                {seg.water_temp_c.map(|t| view! {
                                                    <span class="metric-chip warn">{format!("온도 {}°C", fmt_num(t))}</span>
                                                })}
                                                {seg.agitate.then(|| view! {
                                                    <span class="metric-chip warn">
                                                        {match seg.agitation_note {
                                                            Some(n) => format!("교반: {n}"),
                                                            None => "교반 진행".to_string(),
                                                        }}
                                                    </span>
                                                })}
                                            </div>
                                        </div>
                                    }
                                })}

                                {next_seg.map(|ns| view! {
                                    <div class="timer-next-preview">
                                        <span>"다음"</span>
                                        <strong class=match ns.phase {
                                            BrewPhase::Pour => "timer-text-pour",
                                            BrewPhase::Wait => "timer-text-wait",
                                            BrewPhase::Step => "",
                                        }>
                                            {format!("{}차 {}", ns.step_order, ns.phase.label_ko())}
                                        </strong>
                                        {ns.pour_method.map(|m| view! { <span>{format!("({})", m.label_ko())}</span> })}
                                        <span>{format!("{} · {}초", format_duration_mmss(ns.start_sec), ns.duration_sec())}</span>
                                    </div>
                                })}

                                // Synchronized 2-row timeline driven by the single master clock
                                <div class="timer-tracks" aria-label="브루잉 진행 타임라인">
                                    <div class="timer-track-row">
                                        <span class="timer-track-label">"드립"</span>
                                        <div class="timer-track-bar">
                                            {plan.segments.iter().map(|seg| {
                                                let width_pct = f64::from(seg.duration_sec().max(1)) / f64::from(total_dur) * 100.0;
                                                let seg_cls = match seg.phase {
                                                    BrewPhase::Pour => "timer-seg timer-seg-pour",
                                                    BrewPhase::Wait => "timer-seg timer-seg-wait",
                                                    BrewPhase::Step => "timer-seg timer-seg-step",
                                                };
                                                let title = format!(
                                                    "{}차 {} ({}~{})",
                                                    seg.step_order,
                                                    seg.phase.label_ko(),
                                                    format_duration_mmss(seg.start_sec),
                                                    format_duration_mmss(seg.end_sec)
                                                );
                                                view! {
                                                    <span
                                                        class=seg_cls
                                                        style=format!("width: {width_pct:.3}%;")
                                                        title=title
                                                    ></span>
                                                }
                                            }).collect_view()}
                                            <span
                                                class="timer-playhead"
                                                style=format!("left: {playhead_pct:.2}%;")
                                                aria-hidden="true"
                                            ></span>
                                        </div>
                                    </div>

                                    {plan.is_switch_dripper.then(|| view! {
                                        <div class="timer-track-row">
                                            <span class="timer-track-label">"스위치"</span>
                                            <div class="timer-track-bar">
                                                {plan.switch_intervals.iter().map(|iv| {
                                                    let width_pct = f64::from(iv.duration_sec().max(1)) / f64::from(total_dur) * 100.0;
                                                    let cls = if iv.state == SwitchState::Closed {
                                                        "timer-seg timer-seg-sw-closed"
                                                    } else {
                                                        "timer-seg timer-seg-sw-open"
                                                    };
                                                    let lbl = if iv.state == SwitchState::Closed { "닫힘" } else { "열림" };
                                                    let title = format!(
                                                        "스위치 {lbl} ({}~{})",
                                                        format_duration_mmss(iv.start_sec),
                                                        format_duration_mmss(iv.end_sec)
                                                    );
                                                    view! {
                                                        <span
                                                            class=cls
                                                            style=format!("width: {width_pct:.3}%;")
                                                            title=title
                                                        >
                                                            {(width_pct >= 14.0).then_some(lbl)}
                                                        </span>
                                                    }
                                                }).collect_view()}
                                                <span
                                                    class="timer-playhead"
                                                    style=format!("left: {playhead_pct:.2}%;")
                                                    aria-hidden="true"
                                                ></span>
                                            </div>
                                        </div>
                                    })}
                                    <div class="timer-track-axis">
                                        <span>"00:00"</span>
                                        <span>{format!("목표 {}", format_duration_mmss(total_dur))}</span>
                                    </div>
                                </div>
                            </div>

                            <div class="row" style="justify-content: center; flex-wrap: wrap;">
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
                                    let step_end = if pt.interval_sec > 0 {
                                        pt.start_sec.saturating_add(pt.interval_sec)
                                    } else {
                                        total_dur
                                    };
                                    let is_active = elapsed >= pt.start_sec && elapsed < step_end && elapsed > 0;
                                    let is_done = elapsed >= step_end;
                                    let cls = if is_active {
                                        "step-item active"
                                    } else if is_done {
                                        "step-item done"
                                    } else {
                                        "step-item"
                                    };
                                    let wait_cue = if let (Some(p_s), Some(w_s)) = (pt.pour_duration_sec, pt.wait_duration_sec) {
                                        Some((p_s, w_s))
                                    } else {
                                        None
                                    };
                                    let fallback_interval = if wait_cue.is_none() {
                                        if idx + 1 < total_steps {
                                            Some(format!("다음 차수까지 {}초", pt.interval_sec))
                                        } else if pt.interval_sec > 0 {
                                            Some(format!("완료까지 {}초 대기", pt.interval_sec))
                                        } else {
                                            None
                                        }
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
                                                    {pt.pour_method.map(|m| view! { <span class="metric-chip timer-chip-pour">{m.label_ko()}</span> })}
                                                    {pt.flow_rate_g_per_sec.map(|fr| view! { <span class="metric-chip timer-chip-pour">{format!("{}g/s", fmt_num(fr))}</span> })}
                                                    {wait_cue.map(|(p_s, w_s)| view! {
                                                        <span class="metric-chip timer-chip-pour">{format!("푸어 {p_s}초")}</span>
                                                        {(w_s > 0).then(|| view! {
                                                            <span class="metric-chip timer-chip-wait">{format!("대기 {w_s}초")}</span>
                                                        })}
                                                    })}
                                                    {fallback_interval.map(|c| view! { <span class="metric-chip">{c}</span> })}
                                                    {pt.water_temp_c.map(|t| view! { <span class="metric-chip warn">{format!("{}°C", fmt_num(t))}</span> })}
                                                    {pt.agitate.then(|| view! {
                                                        <span class="metric-chip warn">
                                                            {pt.agitation_note.clone().map(|n| format!("교반: {n}")).unwrap_or_else(|| "교반".to_string())}
                                                        </span>
                                                    })}
                                                    {pt.switch_state.map(|sw| {
                                                        let txt = match (sw, pt.switch_open_after_sec) {
                                                            (SwitchState::Closed, Some(open_s)) => format!("밸브 닫힘→{} 열기", format_duration_mmss(pt.start_sec + open_s)),
                                                            (SwitchState::Closed, None) => "밸브 닫힘".to_string(),
                                                            (SwitchState::Open, _) => "밸브 열림".to_string(),
                                                        };
                                                        let cls = if sw == SwitchState::Closed {
                                                            "metric-chip timer-chip-closed"
                                                        } else {
                                                            "metric-chip positive"
                                                        };
                                                        view! { <span class=cls>{txt}</span> }
                                                    })}
                                                </div>
                                            </div>
                                            <span>
                                                {format!("+{}g → 누적 {}g", fmt_num(pt.water_g), fmt_num(pt.cumulative_water_g))}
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
