use chrono::{DateTime, Utc};
use cofestory_core::{
    CreateCuppingNoteRequest, CuppingNote, CuppingScores, NoteFilter, Recipe, RoastLevel,
    UpdateCuppingNoteRequest, format_duration_mmss, format_signed_diff_g,
};
use leptos::prelude::*;
use uuid::Uuid;

use crate::api::ApiClient;
use crate::components::confirm_dialog::ConfirmDialog;
use crate::components::radar_chart::RadarChart;

/// Optional pre-fill payload forwarded from the brew timer.
#[derive(Debug, Clone)]
pub struct BrewDraftPrefill {
    pub recipe_id: Uuid,
    pub total_time_sec: u32,
}

#[component]
pub fn CuppingNotesView(
    api: RwSignal<ApiClient>,
    recipes: RwSignal<Vec<Recipe>>,
    notes: RwSignal<Vec<CuppingNote>>,
    prefill: RwSignal<Option<BrewDraftPrefill>>,
    on_reload: Callback<()>,
    on_notify: Callback<(String, bool)>,
) -> impl IntoView {
    let filter_q = RwSignal::new(String::new());
    let filter_recipe_id = RwSignal::new(String::new());
    let filter_roast = RwSignal::new(String::new());

    let show_form = RwSignal::new(false);
    let saving = RwSignal::new(false);
    let editing_id = RwSignal::new(Option::<Uuid>::None);
    let editing_brewed_at = RwSignal::new(Option::<DateTime<Utc>>::None);

    let recipe_id = RwSignal::new(String::new());
    let bean_name = RwSignal::new(String::new());
    let roastery = RwSignal::new(String::new());
    let roast_level = RwSignal::new(RoastLevel::MediumLight);
    let grinder_setting = RwSignal::new(String::new());
    let water_temp_c = RwSignal::new("93".to_string());
    let total_time_sec = RwSignal::new(String::new());
    let actual_coffee_g = RwSignal::new("16".to_string());
    let actual_water_g = RwSignal::new("240".to_string());
    let scores = RwSignal::new(CuppingScores::default());
    let tasting_notes = RwSignal::new(String::new());
    let next_adjustment = RwSignal::new(String::new());

    let (confirm_open, set_confirm_open) = signal(false);
    let (confirm_title, set_confirm_title) = signal(String::new());
    let (confirm_message, set_confirm_message) = signal(String::new());
    let delete_target = RwSignal::new(Option::<Uuid>::None);

    // Apply prefill passed from brew timer automatically.
    Effect::new(move |_| {
        if let Some(draft) = prefill.get() {
            let base = recipes
                .get_untracked()
                .into_iter()
                .find(|r| r.id == draft.recipe_id);
            editing_id.set(None);
            editing_brewed_at.set(None);
            recipe_id.set(draft.recipe_id.to_string());
            bean_name.set(String::new());
            roastery.set(String::new());
            roast_level.set(RoastLevel::MediumLight);
            grinder_setting.set(String::new());
            water_temp_c.set("93".to_string());
            total_time_sec.set(if draft.total_time_sec > 0 {
                draft.total_time_sec.to_string()
            } else {
                String::new()
            });
            if let Some(r) = base {
                actual_coffee_g.set(format!("{:.1}", r.ref_coffee_g));
                actual_water_g.set(format!("{:.1}", r.ref_total_water_g()));
            }
            scores.set(CuppingScores::default());
            tasting_notes.set(String::new());
            next_adjustment.set(String::new());
            show_form.set(true);
            prefill.set(None);
        }
    });

    let open_create = move |_| {
        let first = recipes.get_untracked().first().cloned();
        editing_id.set(None);
        editing_brewed_at.set(None);
        if let Some(r) = first {
            recipe_id.set(r.id.to_string());
            actual_coffee_g.set(format!("{:.1}", r.ref_coffee_g));
            actual_water_g.set(format!("{:.1}", r.ref_total_water_g()));
        } else {
            recipe_id.set(String::new());
        }
        bean_name.set(String::new());
        roastery.set(String::new());
        roast_level.set(RoastLevel::MediumLight);
        grinder_setting.set(String::new());
        water_temp_c.set("93".to_string());
        total_time_sec.set(String::new());
        scores.set(CuppingScores::default());
        tasting_notes.set(String::new());
        next_adjustment.set(String::new());
        show_form.set(true);
    };

    let open_edit = move |note: CuppingNote| {
        editing_id.set(Some(note.id));
        editing_brewed_at.set(Some(note.brewed_at));
        recipe_id.set(note.recipe_id.to_string());
        bean_name.set(note.bean_name);
        roastery.set(note.roastery.unwrap_or_default());
        roast_level.set(note.roast_level);
        grinder_setting.set(note.grinder_setting);
        water_temp_c.set(format!("{:.1}", note.water_temp_c));
        total_time_sec.set(
            note.total_time_sec
                .map(|v| v.to_string())
                .unwrap_or_default(),
        );
        actual_coffee_g.set(format!("{:.1}", note.actual_coffee_g));
        actual_water_g.set(format!("{:.1}", note.actual_water_g));
        scores.set(note.scores);
        tasting_notes.set(note.tasting_notes.unwrap_or_default());
        next_adjustment.set(note.next_adjustment.unwrap_or_default());
        show_form.set(true);
    };

    let apply_filters = move || {
        let filter = NoteFilter {
            recipe_id: Uuid::parse_str(filter_recipe_id.get_untracked().trim()).ok(),
            roast_level: filter_roast
                .get_untracked()
                .trim()
                .parse::<RoastLevel>()
                .ok(),
            q: {
                let s = filter_q.get_untracked();
                if s.trim().is_empty() { None } else { Some(s) }
            },
        };
        let client = api.get_untracked();
        leptos::task::spawn_local(async move {
            match client.list_notes(&filter).await {
                Ok(list) => notes.set(list),
                Err(err) => on_notify.run((err, true)),
            }
        });
    };

    let live_comparison = Memo::new(move |_| {
        let rid = Uuid::parse_str(recipe_id.get().trim()).ok()?;
        let base = recipes.get().into_iter().find(|r| r.id == rid)?;
        let ac = actual_coffee_g.get().trim().parse::<f64>().ok()?;
        let aw = actual_water_g.get().trim().parse::<f64>().ok()?;
        let coffee_diff = ac - base.ref_coffee_g;
        let water_diff = aw - base.ref_total_water_g();
        let ratio = if ac > 0.0 {
            format!("1 : {:.1}", aw / ac)
        } else {
            "-".to_string()
        };
        Some((coffee_diff, water_diff, ratio, base.ref_ratio_formatted()))
    });

    let handle_submit = move |ev: leptos::ev::SubmitEvent| {
        ev.prevent_default();
        if saving.get_untracked() {
            return;
        }
        let rid = match Uuid::parse_str(recipe_id.get_untracked().trim()) {
            Ok(id) => id,
            Err(_) => {
                on_notify.run(("기준 레시피를 먼저 선택해 주세요.".to_string(), true));
                return;
            }
        };
        let temp = match water_temp_c.get_untracked().trim().parse::<f64>() {
            Ok(v) if (0.0..=100.0).contains(&v) => v,
            _ => {
                on_notify.run(("물 온도는 0~100°C 범위여야 합니다.".to_string(), true));
                return;
            }
        };
        let coffee_g = match actual_coffee_g.get_untracked().trim().parse::<f64>() {
            Ok(v) if v > 0.0 && v.is_finite() => v,
            _ => {
                on_notify.run(("실제 커피 양은 0보다 큰 숫자여야 합니다.".to_string(), true));
                return;
            }
        };
        let water_g = match actual_water_g.get_untracked().trim().parse::<f64>() {
            Ok(v) if v > 0.0 && v.is_finite() => v,
            _ => {
                on_notify.run(("실제 물량은 0보다 큰 숫자여야 합니다.".to_string(), true));
                return;
            }
        };
        let time_opt = {
            let raw = total_time_sec.get_untracked();
            if raw.trim().is_empty() {
                None
            } else {
                match raw.trim().parse::<u32>() {
                    Ok(v) => Some(v),
                    Err(_) => {
                        on_notify
                            .run(("총 추출 시간은 정수(초)로 입력해 주세요.".to_string(), true));
                        return;
                    }
                }
            }
        };

        let target_id = editing_id.get_untracked();
        let brewed_at_val = editing_brewed_at.get_untracked();
        let client = api.get_untracked();
        let bean = bean_name.get_untracked();
        let roastery_opt = non_empty_opt(roastery.get_untracked());
        let roast = roast_level.get_untracked();
        let setting = grinder_setting.get_untracked();
        let sc = scores.get_untracked();
        let tasting_opt = non_empty_opt(tasting_notes.get_untracked());
        let adj_opt = non_empty_opt(next_adjustment.get_untracked());

        saving.set(true);
        leptos::task::spawn_local(async move {
            let result = match target_id {
                None => {
                    let req = CreateCuppingNoteRequest {
                        recipe_id: rid,
                        brewed_at: None,
                        bean_name: bean,
                        roastery: roastery_opt,
                        roast_level: roast,
                        grinder_setting: setting,
                        water_temp_c: temp,
                        total_time_sec: time_opt,
                        actual_coffee_g: coffee_g,
                        actual_water_g: water_g,
                        scores: sc,
                        tasting_notes: tasting_opt,
                        next_adjustment: adj_opt,
                    };
                    client
                        .create_note(&req)
                        .await
                        .map(|_| "커핑 노트를 저장했습니다.")
                }
                Some(id) => {
                    let req = UpdateCuppingNoteRequest {
                        recipe_id: rid,
                        brewed_at: brewed_at_val.unwrap_or_else(Utc::now),
                        bean_name: bean,
                        roastery: roastery_opt,
                        roast_level: roast,
                        grinder_setting: setting,
                        water_temp_c: temp,
                        total_time_sec: time_opt,
                        actual_coffee_g: coffee_g,
                        actual_water_g: water_g,
                        scores: sc,
                        tasting_notes: tasting_opt,
                        next_adjustment: adj_opt,
                    };
                    client
                        .update_note(id, &req)
                        .await
                        .map(|_| "커핑 노트를 수정했습니다.")
                }
            };
            saving.set(false);
            match result {
                Ok(msg) => {
                    show_form.set(false);
                    on_notify.run((msg.to_string(), false));
                    on_reload.run(());
                }
                Err(err) => on_notify.run((err, true)),
            }
        });
    };

    let on_confirm_delete = Callback::new(move |()| {
        if let Some(id) = delete_target.get_untracked() {
            let client = api.get_untracked();
            leptos::task::spawn_local(async move {
                match client.delete_note(id).await {
                    Ok(()) => {
                        on_notify
                            .run(("커핑 노트를 삭제(소프트 삭제)했습니다.".to_string(), false));
                        on_reload.run(());
                    }
                    Err(err) => on_notify.run((err, true)),
                }
            });
        }
        delete_target.set(None);
        set_confirm_open.set(false);
    });

    let on_cancel_delete = Callback::new(move |()| {
        delete_target.set(None);
        set_confirm_open.set(false);
    });

    view! {
        <section>
            <div class="page-header">
                <div>
                    <h1>"커핑 노트"</h1>
                    <p>"변동 변수(분쇄도·물 온도·실제 추출량)와 7항목 향미 평가를 기록합니다."</p>
                </div>
                <button type="button" class="btn btn-primary" on:click=open_create>
                    "+ 새 커핑 노트"
                </button>
            </div>

            <search>
                <form
                    class="filter-bar"
                    on:submit=move |ev| {
                        ev.prevent_default();
                        apply_filters();
                    }
                >
                    <div class="field grow">
                        <label for="note-search-q">"검색"</label>
                        <input
                            id="note-search-q"
                            type="search"
                            placeholder="원두명, 로스터리, 향미 노트..."
                            prop:value=move || filter_q.get()
                            on:input=move |ev| filter_q.set(event_target_value(&ev))
                        />
                    </div>
                    <div class="field">
                        <label for="note-filter-recipe">"레시피"</label>
                        <select
                            id="note-filter-recipe"
                            on:change=move |ev| {
                                filter_recipe_id.set(event_target_value(&ev));
                                apply_filters();
                            }
                        >
                            <option value="">"전체 레시피"</option>
                            {move || {
                                recipes
                                    .get()
                                    .into_iter()
                                    .map(|r| {
                                        view! { <option value=r.id.to_string()>{r.name}</option> }
                                    })
                                    .collect_view()
                            }}
                        </select>
                    </div>
                    <div class="field">
                        <label for="note-filter-roast">"배전도"</label>
                        <select
                            id="note-filter-roast"
                            on:change=move |ev| {
                                filter_roast.set(event_target_value(&ev));
                                apply_filters();
                            }
                        >
                            <option value="">"전체 배전도"</option>
                            {RoastLevel::all()
                                .into_iter()
                                .map(|rl| {
                                    view! { <option value=rl.as_str()>{rl.label_ko()}</option> }
                                })
                                .collect_view()}
                        </select>
                    </div>
                    <button type="submit" class="btn">"필터 적용"</button>
                </form>
            </search>

            <Show when=move || show_form.get()>
                <form class="card stack" style="margin-block-end: 1.5rem;" on:submit=handle_submit>
                    <div class="row-between">
                        <h2 class="card-title">
                            {move || if editing_id.get().is_some() { "커핑 노트 수정" } else { "새 커핑 노트 작성" }}
                        </h2>
                        <button type="button" class="btn btn-sm" on:click=move |_| show_form.set(false)>
                            "닫기"
                        </button>
                    </div>

                    <div class="form-grid">
                        <div class="field">
                            <label for="note-recipe">"기준 레시피 *"</label>
                            <select
                                id="note-recipe"
                                required
                                on:change=move |ev| recipe_id.set(event_target_value(&ev))
                            >
                                <option value="">"레시피 선택..."</option>
                                {move || {
                                    let current = recipe_id.get();
                                    recipes
                                        .get()
                                        .into_iter()
                                        .map(|r| {
                                            let selected = r.id.to_string() == current;
                                            let label = format!("{} ({})", r.name, r.ref_ratio_formatted());
                                            view! {
                                                <option value=r.id.to_string() selected=selected>
                                                    {label}
                                                </option>
                                            }
                                        })
                                        .collect_view()
                                }}
                            </select>
                        </div>
                        <div class="field">
                            <label for="note-bean">"원두명 *"</label>
                            <input
                                id="note-bean"
                                type="text"
                                required
                                placeholder="예: 에티오피아 예가체프"
                                prop:value=move || bean_name.get()
                                on:input=move |ev| bean_name.set(event_target_value(&ev))
                            />
                        </div>
                        <div class="field">
                            <label for="note-roastery">"로스터리"</label>
                            <input
                                id="note-roastery"
                                type="text"
                                placeholder="예: 로스터리명"
                                prop:value=move || roastery.get()
                                on:input=move |ev| roastery.set(event_target_value(&ev))
                            />
                        </div>
                        <div class="field">
                            <label for="note-grinder-setting">"그라인더 단계 *"</label>
                            <input
                                id="note-grinder-setting"
                                type="text"
                                required
                                placeholder="예: 24 클릭 / 4.5"
                                prop:value=move || grinder_setting.get()
                                on:input=move |ev| grinder_setting.set(event_target_value(&ev))
                            />
                        </div>
                        <div class="field">
                            <label for="note-temp">"물 온도 (°C) *"</label>
                            <input
                                id="note-temp"
                                type="number"
                                step="0.5"
                                min="0"
                                max="100"
                                required
                                prop:value=move || water_temp_c.get()
                                on:input=move |ev| water_temp_c.set(event_target_value(&ev))
                            />
                        </div>
                        <div class="field">
                            <label for="note-time">"총 추출 시간 (초)"</label>
                            <input
                                id="note-time"
                                type="number"
                                step="1"
                                min="0"
                                placeholder="예: 165"
                                prop:value=move || total_time_sec.get()
                                on:input=move |ev| total_time_sec.set(event_target_value(&ev))
                            />
                        </div>
                        <div class="field">
                            <label for="note-actual-coffee">"실제 커피 양 (g) *"</label>
                            <input
                                id="note-actual-coffee"
                                type="number"
                                step="0.1"
                                min="0.1"
                                required
                                prop:value=move || actual_coffee_g.get()
                                on:input=move |ev| actual_coffee_g.set(event_target_value(&ev))
                            />
                        </div>
                        <div class="field">
                            <label for="note-actual-water">"실제 물량 (g) *"</label>
                            <input
                                id="note-actual-water"
                                type="number"
                                step="0.5"
                                min="1"
                                required
                                prop:value=move || actual_water_g.get()
                                on:input=move |ev| actual_water_g.set(event_target_value(&ev))
                            />
                        </div>
                    </div>

                    {move || live_comparison.get().map(|(c_diff, w_diff, actual_r, ref_r)| view! {
                        <div class="metric-strip">
                            <span class="metric-chip">{format!("기준 비율 {ref_r}")}</span>
                            <span class="metric-chip positive">{format!("실제 비율 {actual_r}")}</span>
                            <span class="metric-chip warn">{format!("커피 오차 {}", format_signed_diff_g(c_diff))}</span>
                            <span class="metric-chip warn">{format!("물량 오차 {}", format_signed_diff_g(w_diff))}</span>
                        </div>
                    })}

                    <fieldset class="roast-fieldset">
                        <legend>"배전도 (Roast Level)"</legend>
                        <div class="radio-group">
                            {RoastLevel::all()
                                .into_iter()
                                .map(|rl| {
                                    let id = format!("roast-{}", rl.as_str());
                                    view! {
                                        <label class="radio-option" for=id.clone()>
                                            <input
                                                id=id.clone()
                                                type="radio"
                                                name="roast_level"
                                                value=rl.as_str()
                                                prop:checked=move || roast_level.get() == rl
                                                on:change=move |_| roast_level.set(rl)
                                            />
                                            <span>{rl.label_ko()}</span>
                                        </label>
                                    }
                                })
                                .collect_view()}
                        </div>
                    </fieldset>

                    <div class="note-layout">
                        <div class="score-grid">
                            <ScoreSlider label="향 (Aroma)" value=Signal::derive(move || scores.get().aroma) on_change=Callback::new(move |v| scores.update(|s| s.aroma = v)) />
                            <ScoreSlider label="산미 (Acidity)" value=Signal::derive(move || scores.get().acidity) on_change=Callback::new(move |v| scores.update(|s| s.acidity = v)) />
                            <ScoreSlider label="단맛 (Sweetness)" value=Signal::derive(move || scores.get().sweetness) on_change=Callback::new(move |v| scores.update(|s| s.sweetness = v)) />
                            <ScoreSlider label="쓴맛 (Bitterness)" value=Signal::derive(move || scores.get().bitterness) on_change=Callback::new(move |v| scores.update(|s| s.bitterness = v)) />
                            <ScoreSlider label="바디 (Body)" value=Signal::derive(move || scores.get().body) on_change=Callback::new(move |v| scores.update(|s| s.body = v)) />
                            <ScoreSlider label="밸런스 (Balance)" value=Signal::derive(move || scores.get().balance) on_change=Callback::new(move |v| scores.update(|s| s.balance = v)) />
                            <ScoreSlider label="종합 (Overall)" value=Signal::derive(move || scores.get().overall) on_change=Callback::new(move |v| scores.update(|s| s.overall = v)) />
                        </div>
                        {move || view! { <RadarChart scores=scores.get() /> }}
                    </div>

                    <div class="form-grid">
                        <div class="field">
                            <label for="note-tasting">"향미 노트"</label>
                            <textarea
                                id="note-tasting"
                                placeholder="예: 자스민, 백도, 꿀, 깔끔한 후미..."
                                prop:value=move || tasting_notes.get()
                                on:input=move |ev| tasting_notes.set(event_target_value(&ev))
                            ></textarea>
                        </div>
                        <div class="field">
                            <label for="note-next">"다음 추출 조절 메모"</label>
                            <textarea
                                id="note-next"
                                placeholder="예: 분쇄도 1클릭 가늘게, 물 온도 92°C로 낮추기..."
                                prop:value=move || next_adjustment.get()
                                on:input=move |ev| next_adjustment.set(event_target_value(&ev))
                            ></textarea>
                        </div>
                    </div>

                    <div class="row" style="justify-content: flex-end;">
                        <button type="button" class="btn" on:click=move |_| show_form.set(false)>
                            "취소"
                        </button>
                        <button type="submit" class="btn btn-primary" disabled=move || saving.get()>
                            {move || if saving.get() { "저장 중..." } else { "노트 저장" }}
                        </button>
                    </div>
                </form>
            </Show>

            {move || {
                let list = notes.get();
                let recipe_map = recipes.get();
                if list.is_empty() {
                    view! {
                        <div class="empty-state">
                            <p>"기록된 커핑 노트가 없습니다. 추출 후 첫 노트를 남겨 보세요."</p>
                        </div>
                    }
                    .into_any()
                } else {
                    view! {
                        <div class="stack">
                            {list
                                .into_iter()
                                .map(|note| {
                                    let recipe = recipe_map.iter().find(|r| r.id == note.recipe_id);
                                    let note_for_edit = note.clone();
                                    let note_id = note.id;
                                    let bean_for_del = note.bean_name.clone();
                                    let recipe_name = recipe
                                        .map(|r| r.name.clone())
                                        .unwrap_or_else(|| "삭제된 레시피".to_string());
                                    let metrics_view = recipe.map(|r| {
                                        let m = note.metrics(r);
                                        view! {
                                            <div class="metric-strip">
                                                <span class="metric-chip positive">
                                                    {format!("실제 비율 {}", note.actual_ratio_formatted())}
                                                </span>
                                                <span class="metric-chip warn">
                                                    {format!("커피 오차 {}", format_signed_diff_g(m.coffee_diff_g))}
                                                </span>
                                                <span class="metric-chip warn">
                                                    {format!("물량 오차 {}", format_signed_diff_g(m.water_diff_g))}
                                                </span>
                                                <span class="metric-chip">
                                                    {format!("평균 {:.2}/5.0", m.score_average)}
                                                </span>
                                            </div>
                                        }
                                    });
                                    view! {
                                        <article class="card note-layout">
                                            <div class="stack">
                                                <div class="row-between">
                                                    <div>
                                                        <h2 class="card-title">{note.bean_name}</h2>
                                                        <p class="card-meta" style="margin: 0.15rem 0 0;">
                                                            {format!(
                                                                "{} · {} · {} · {}°C{}",
                                                                recipe_name,
                                                                note.roast_level.label_ko(),
                                                                note.grinder_setting,
                                                                note.water_temp_c,
                                                                note.total_time_sec.map(|t| format!(" · {}", format_duration_mmss(t))).unwrap_or_default()
                                                            )}
                                                        </p>
                                                    </div>
                                                    <span class="metric-chip">
                                                        {note.brewed_at.format("%Y-%m-%d").to_string()}
                                                    </span>
                                                </div>

                                                {note.roastery.map(|ro| view! {
                                                    <p class="card-meta" style="margin: 0;">{format!("로스터리: {ro}")}</p>
                                                })}

                                                {metrics_view}

                                                {note.tasting_notes.map(|tn| view! {
                                                    <p style="margin: 0;"><strong>"향미: "</strong>{tn}</p>
                                                })}

                                                {note.next_adjustment.map(|adj| view! {
                                                    <p class="card-meta" style="margin: 0;"><strong>"다음 조절: "</strong>{adj}</p>
                                                })}

                                                <div class="row">
                                                    <button
                                                        type="button"
                                                        class="btn btn-sm"
                                                        on:click=move |_| open_edit(note_for_edit.clone())
                                                    >
                                                        "수정"
                                                    </button>
                                                    <button
                                                        type="button"
                                                        class="btn btn-sm btn-danger"
                                                        on:click=move |_| {
                                                            delete_target.set(Some(note_id));
                                                            set_confirm_title.set("커핑 노트 삭제".to_string());
                                                            set_confirm_message.set(format!(
                                                                "'{bean_for_del}' 커핑 노트를 삭제하시겠습니까? 동기화 충돌 방지를 위해 소프트 삭제됩니다."
                                                            ));
                                                            set_confirm_open.set(true);
                                                        }
                                                    >
                                                        "삭제"
                                                    </button>
                                                </div>
                                            </div>
                                            <RadarChart scores=note.scores />
                                        </article>
                                    }
                                })
                                .collect_view()}
                        </div>
                    }
                    .into_any()
                }
            }}

            <ConfirmDialog
                open=confirm_open
                title=confirm_title
                message=confirm_message
                confirm_label="삭제"
                on_confirm=on_confirm_delete
                on_cancel=on_cancel_delete
            />
        </section>
    }
}

#[component]
fn ScoreSlider(label: &'static str, value: Signal<f64>, on_change: Callback<f64>) -> impl IntoView {
    view! {
        <div class="score-item">
            <div class="row-between">
                <span style="font-size: 0.85rem; font-weight: 700;">{label}</span>
                <span class="metric-chip">{move || format!("{:.1}", value.get())}</span>
            </div>
            <input
                type="range"
                min="1"
                max="5"
                step="0.5"
                aria-label=label
                prop:value=move || format!("{:.1}", value.get())
                on:input=move |ev| {
                    if let Ok(v) = event_target_value(&ev).parse::<f64>() {
                        on_change.run(v);
                    }
                }
            />
        </div>
    }
}

fn non_empty_opt(raw: String) -> Option<String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        None
    } else {
        Some(trimmed.to_string())
    }
}
