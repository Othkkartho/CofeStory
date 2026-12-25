use chrono::{DateTime, Utc};
use cofestory_core::{
    Bean, CreateCuppingNoteRequest, CuppingNote, CuppingScores, EquipmentItem, EquipmentKind,
    NoteFilter, Recipe, RoastLevel, UpdateCuppingNoteRequest, format_duration_mmss,
    format_signed_diff_g,
};
use leptos::prelude::*;
use uuid::Uuid;

use crate::api::ApiClient;
use crate::components::confirm_dialog::ConfirmDialog;
use crate::components::flavor_wheel::FlavorWheelExplorer;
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
    equipment: RwSignal<Vec<EquipmentItem>>,
    beans: RwSignal<Vec<Bean>>,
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
    let bean_id = RwSignal::new(String::new());
    let bean_name = RwSignal::new(String::new());
    let roastery = RwSignal::new(String::new());
    let roast_date = RwSignal::new(String::new());
    let roast_level = RwSignal::new(RoastLevel::MediumLight);
    let actual_grinder = RwSignal::new(String::new());
    let actual_filter = RwSignal::new(String::new());
    let grinder_setting = RwSignal::new(String::new());
    let actual_micron = RwSignal::new(String::new());
    let water_temp_c = RwSignal::new("93".to_string());
    let total_time_sec = RwSignal::new(String::new());
    let actual_coffee_g = RwSignal::new("16".to_string());
    let actual_water_g = RwSignal::new("240".to_string());
    let actual_yield_g = RwSignal::new(String::new());
    let scores = RwSignal::new(CuppingScores::default());
    let tasting_notes = RwSignal::new(String::new());
    let cupping_memo = RwSignal::new(String::new());

    // Flavor Wheel Picker modal state
    let wheel_dialog_ref = NodeRef::<leptos::html::Dialog>::new();
    let wheel_selected = RwSignal::new(Vec::<String>::new());

    let (confirm_open, set_confirm_open) = signal(false);
    let (confirm_title, set_confirm_title) = signal(String::new());
    let (confirm_message, set_confirm_message) = signal(String::new());
    let delete_target = RwSignal::new(Option::<Uuid>::None);

    let grinders = Memo::new(move |_| {
        equipment
            .get()
            .into_iter()
            .filter(|e| e.kind == EquipmentKind::Grinder)
            .collect::<Vec<_>>()
    });
    let filters = Memo::new(move |_| {
        equipment
            .get()
            .into_iter()
            .filter(|e| e.kind == EquipmentKind::Filter)
            .collect::<Vec<_>>()
    });

    let apply_recipe_defaults = move |rid: Uuid| {
        if let Some(r) = recipes.get_untracked().into_iter().find(|r| r.id == rid) {
            actual_coffee_g.set(format!("{:.1}", r.ref_coffee_g));
            actual_water_g.set(format!("{:.1}", r.ref_total_water_g()));
            if actual_grinder.get_untracked().trim().is_empty()
                && let Some(g) = r.grinder
            {
                actual_grinder.set(g);
            }
            if actual_filter.get_untracked().trim().is_empty()
                && let Some(f) = r.filter
            {
                actual_filter.set(f);
            }
            if let Some(t) = r.water_temp_max_c.or(r.water_temp_min_c) {
                water_temp_c.set(format!("{t:.1}"));
            }
        }
    };

    // Apply prefill passed from brew timer automatically.
    Effect::new(move |_| {
        if let Some(draft) = prefill.get() {
            editing_id.set(None);
            editing_brewed_at.set(None);
            recipe_id.set(draft.recipe_id.to_string());
            bean_id.set(String::new());
            bean_name.set(String::new());
            roastery.set(String::new());
            roast_date.set(String::new());
            roast_level.set(RoastLevel::MediumLight);
            actual_grinder.set(String::new());
            actual_filter.set(String::new());
            grinder_setting.set(String::new());
            actual_micron.set(String::new());
            actual_yield_g.set(String::new());
            total_time_sec.set(if draft.total_time_sec > 0 {
                draft.total_time_sec.to_string()
            } else {
                String::new()
            });
            apply_recipe_defaults(draft.recipe_id);
            scores.set(CuppingScores::default());
            tasting_notes.set(String::new());
            cupping_memo.set(String::new());
            show_form.set(true);
            prefill.set(None);
        }
    });

    let open_create = move |_| {
        let first = recipes.get_untracked().first().cloned();
        editing_id.set(None);
        editing_brewed_at.set(None);
        actual_grinder.set(String::new());
        actual_filter.set(String::new());
        if let Some(r) = first {
            recipe_id.set(r.id.to_string());
            apply_recipe_defaults(r.id);
        } else {
            recipe_id.set(String::new());
        }
        bean_id.set(String::new());
        bean_name.set(String::new());
        roastery.set(String::new());
        roast_date.set(String::new());
        roast_level.set(RoastLevel::MediumLight);
        grinder_setting.set(String::new());
        actual_micron.set(String::new());
        total_time_sec.set(String::new());
        actual_yield_g.set(String::new());
        scores.set(CuppingScores::default());
        tasting_notes.set(String::new());
        cupping_memo.set(String::new());
        show_form.set(true);
    };

    let open_edit = move |note: CuppingNote| {
        editing_id.set(Some(note.id));
        editing_brewed_at.set(Some(note.brewed_at));
        recipe_id.set(note.recipe_id.to_string());
        bean_id.set(note.bean_id.map(|id| id.to_string()).unwrap_or_default());
        bean_name.set(note.bean_name);
        roastery.set(note.roastery.unwrap_or_default());
        roast_date.set(note.roast_date.unwrap_or_default());
        roast_level.set(note.roast_level);
        actual_grinder.set(note.actual_grinder.unwrap_or_default());
        actual_filter.set(note.actual_filter.unwrap_or_default());
        grinder_setting.set(note.grinder_setting);
        actual_micron.set(
            note.actual_micron
                .map(|v| v.to_string())
                .unwrap_or_default(),
        );
        water_temp_c.set(format!("{:.1}", note.water_temp_c));
        total_time_sec.set(
            note.total_time_sec
                .map(|v| v.to_string())
                .unwrap_or_default(),
        );
        actual_coffee_g.set(format!("{:.1}", note.actual_coffee_g));
        actual_water_g.set(format!("{:.1}", note.actual_water_g));
        actual_yield_g.set(
            note.actual_yield_g
                .map(|v| format!("{v:.1}"))
                .unwrap_or_default(),
        );
        scores.set(note.scores);
        tasting_notes.set(note.tasting_notes.unwrap_or_default());
        cupping_memo.set(note.cupping_memo.unwrap_or_default());
        show_form.set(true);
    };

    let open_wheel_modal = move |_| {
        let existing: Vec<String> = tasting_notes
            .get_untracked()
            .split(',')
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(ToString::to_string)
            .collect();
        wheel_selected.set(existing);
        if let Some(el) = wheel_dialog_ref.get() {
            #[cfg(target_arch = "wasm32")]
            {
                let dialog: &web_sys::HtmlDialogElement = &el;
                if !dialog.open() {
                    let _ = dialog.show_modal();
                }
            }
            #[cfg(not(target_arch = "wasm32"))]
            {
                let _ = el;
            }
        }
    };

    let close_wheel_modal = move |apply: bool| {
        if apply {
            let joined = wheel_selected.get_untracked().join(", ");
            tasting_notes.set(joined);
        }
        if let Some(el) = wheel_dialog_ref.get() {
            #[cfg(target_arch = "wasm32")]
            {
                let dialog: &web_sys::HtmlDialogElement = &el;
                if dialog.open() {
                    dialog.close();
                }
            }
            #[cfg(not(target_arch = "wasm32"))]
            {
                let _ = el;
            }
        }
    };

    let toggle_wheel_note = Callback::new(move |label: String| {
        wheel_selected.update(|list| {
            if let Some(pos) = list.iter().position(|n| n == &label) {
                list.remove(pos);
            } else {
                list.push(label);
            }
        });
    });

    let apply_filters = move || {
        let filter = NoteFilter {
            recipe_id: Uuid::parse_str(filter_recipe_id.get_untracked().trim()).ok(),
            roast_level: filter_roast
                .get_untracked()
                .trim()
                .parse::<RoastLevel>()
                .ok(),
            q: non_empty_opt(filter_q.get_untracked()),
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
        let yield_ratio = actual_yield_g
            .get()
            .trim()
            .parse::<f64>()
            .ok()
            .filter(|&y| y > 0.0 && ac > 0.0)
            .map(|y| format!("1 : {:.1}", y / ac));
        let coffee_diff = ac - base.ref_coffee_g;
        let water_diff = aw - base.ref_total_water_g();
        let ratio = if ac > 0.0 {
            format!("1 : {:.1}", aw / ac)
        } else {
            "-".to_string()
        };
        Some((
            coffee_diff,
            water_diff,
            ratio,
            base.ref_ratio_formatted(),
            yield_ratio,
        ))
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
        let yield_opt = {
            let raw = actual_yield_g.get_untracked();
            if raw.trim().is_empty() {
                None
            } else {
                match raw.trim().parse::<f64>() {
                    Ok(v) if v > 0.0 && v.is_finite() => Some(v),
                    _ => {
                        on_notify.run((
                            "최종 추출량(커피 나온 양)은 0보다 큰 숫자여야 합니다.".to_string(),
                            true,
                        ));
                        return;
                    }
                }
            }
        };
        let micron_opt = {
            let raw = actual_micron.get_untracked();
            if raw.trim().is_empty() {
                None
            } else {
                match raw.trim().parse::<u32>() {
                    Ok(v) => Some(v),
                    Err(_) => {
                        on_notify.run(("실제 마이크론은 정수(µm)여야 합니다.".to_string(), true));
                        return;
                    }
                }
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
        let bean_id_opt = Uuid::parse_str(bean_id.get_untracked().trim()).ok();
        let bean = bean_name.get_untracked();
        let roastery_opt = non_empty_opt(roastery.get_untracked());
        let roast_date_opt = non_empty_opt(roast_date.get_untracked());
        let roast = roast_level.get_untracked();
        let grinder_opt = non_empty_opt(actual_grinder.get_untracked());
        let filter_opt = non_empty_opt(actual_filter.get_untracked());
        let setting = grinder_setting.get_untracked();
        let sc = scores.get_untracked();
        let tasting_opt = non_empty_opt(tasting_notes.get_untracked());
        let memo_opt = non_empty_opt(cupping_memo.get_untracked());

        saving.set(true);
        leptos::task::spawn_local(async move {
            let result = match target_id {
                None => client
                    .create_note(&CreateCuppingNoteRequest {
                        recipe_id: rid,
                        brewed_at: None,
                        bean_id: bean_id_opt,
                        bean_name: bean,
                        roastery: roastery_opt,
                        roast_date: roast_date_opt,
                        roast_level: roast,
                        actual_grinder: grinder_opt,
                        actual_filter: filter_opt,
                        grinder_setting: setting,
                        actual_micron: micron_opt,
                        water_temp_c: temp,
                        total_time_sec: time_opt,
                        actual_coffee_g: coffee_g,
                        actual_water_g: water_g,
                        actual_yield_g: yield_opt,
                        scores: sc,
                        tasting_notes: tasting_opt,
                        cupping_memo: memo_opt,
                    })
                    .await
                    .map(|_| "커핑 노트를 저장했습니다."),
                Some(id) => client
                    .update_note(
                        id,
                        &UpdateCuppingNoteRequest {
                            recipe_id: rid,
                            brewed_at: brewed_at_val.unwrap_or_else(Utc::now),
                            bean_id: bean_id_opt,
                            bean_name: bean,
                            roastery: roastery_opt,
                            roast_date: roast_date_opt,
                            roast_level: roast,
                            actual_grinder: grinder_opt,
                            actual_filter: filter_opt,
                            grinder_setting: setting,
                            actual_micron: micron_opt,
                            water_temp_c: temp,
                            total_time_sec: time_opt,
                            actual_coffee_g: coffee_g,
                            actual_water_g: water_g,
                            actual_yield_g: yield_opt,
                            scores: sc,
                            tasting_notes: tasting_opt,
                            cupping_memo: memo_opt,
                        },
                    )
                    .await
                    .map(|_| "커핑 노트를 수정했습니다."),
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
            <datalist id="note-grinder-options">
                {move || grinders.get().into_iter().map(|g| view! { <option value=g.name /> }).collect_view()}
            </datalist>
            <datalist id="note-filter-options">
                {move || filters.get().into_iter().map(|f| view! { <option value=f.name /> }).collect_view()}
            </datalist>

            <div class="page-header">
                <div>
                    <h1>"커핑 노트"</h1>
                    <p>"실제 추출 변수(그라인더·분쇄도·물 온도·최종 추출량)와 산미·단맛·쓴맛, 100점 종합 점수를 기록합니다."</p>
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
                            placeholder="원두명, 로스터리, 향미 노트, 커핑 메모..."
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
                                    .map(|r| view! { <option value=r.id.to_string()>{r.name}</option> })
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
                                .map(|rl| view! { <option value=rl.as_str()>{rl.label_ko()}</option> })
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
                                on:change=move |ev| {
                                    let val = event_target_value(&ev);
                                    recipe_id.set(val.clone());
                                    if let Ok(rid) = Uuid::parse_str(val.trim()) {
                                        apply_recipe_defaults(rid);
                                    }
                                }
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
                            <label for="note-saved-bean">"저장된 원두 불러오기 (선택)"</label>
                            <select
                                id="note-saved-bean"
                                on:change=move |ev| {
                                    let val = event_target_value(&ev);
                                    bean_id.set(val.clone());
                                    if let Ok(bid) = Uuid::parse_str(val.trim())
                                        && let Some(b) = beans.get_untracked().into_iter().find(|b| b.id == bid)
                                    {
                                        bean_name.set(b.name);
                                        roastery.set(b.roastery.unwrap_or_default());
                                        roast_date.set(b.roast_date.unwrap_or_default());
                                        if let Some(rl) = b.roast_level {
                                            roast_level.set(rl);
                                        }
                                    }
                                }
                            >
                                <option value="">"직접 입력..."</option>
                                {move || {
                                    let current = bean_id.get();
                                    beans
                                        .get()
                                        .into_iter()
                                        .map(|b| {
                                            let selected = b.id.to_string() == current;
                                            let label = match b.roast_date.as_deref() {
                                                Some(d) => format!("{} ({d})", b.name),
                                                None => b.name.clone(),
                                            };
                                            view! {
                                                <option value=b.id.to_string() selected=selected>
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
                            <label for="note-roast-date">"로스팅 날짜"</label>
                            <input
                                id="note-roast-date"
                                type="date"
                                prop:value=move || roast_date.get()
                                on:input=move |ev| roast_date.set(event_target_value(&ev))
                            />
                        </div>
                        <div class="field">
                            <label for="note-actual-grinder">"실제 그라인더 (선택)"</label>
                            <input
                                id="note-actual-grinder"
                                type="text"
                                list="note-grinder-options"
                                placeholder="선택 또는 새 이름 (자동 저장)"
                                prop:value=move || actual_grinder.get()
                                on:input=move |ev| actual_grinder.set(event_target_value(&ev))
                            />
                        </div>
                        <div class="field">
                            <label for="note-actual-filter">"실제 필터 (선택)"</label>
                            <input
                                id="note-actual-filter"
                                type="text"
                                list="note-filter-options"
                                placeholder="선택 또는 새 이름 (자동 저장)"
                                prop:value=move || actual_filter.get()
                                on:input=move |ev| actual_filter.set(event_target_value(&ev))
                            />
                        </div>
                        <div class="field">
                            <label for="note-grinder-setting">"실제 분쇄도 *"</label>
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
                            <label for="note-actual-micron">"실제 마이크론 (µm, 선택)"</label>
                            <input
                                id="note-actual-micron"
                                type="number"
                                step="1"
                                min="1"
                                placeholder="예: 680"
                                prop:value=move || actual_micron.get()
                                on:input=move |ev| actual_micron.set(event_target_value(&ev))
                            />
                        </div>
                        <div class="field">
                            <label for="note-temp">"실제 물 온도 (°C) *"</label>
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
                        <div class="field">
                            <label for="note-actual-yield">"최종 추출량 / 나온 양 (g)"</label>
                            <input
                                id="note-actual-yield"
                                type="number"
                                step="0.5"
                                min="1"
                                placeholder="예: 210"
                                prop:value=move || actual_yield_g.get()
                                on:input=move |ev| actual_yield_g.set(event_target_value(&ev))
                            />
                        </div>
                    </div>

                    {move || live_comparison.get().map(|(c_diff, w_diff, actual_r, ref_r, yield_r)| view! {
                        <div class="metric-strip">
                            <span class="metric-chip">{format!("기준 비율 {ref_r}")}</span>
                            <span class="metric-chip positive">{format!("실제 비율 {actual_r}")}</span>
                            {yield_r.map(|yr| view! { <span class="metric-chip positive">{format!("추출 수율비 {yr}")}</span> })}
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
                        <div class="stack">
                            <div class="score-item stack" style="gap: 0.45rem;">
                                <div class="row-between">
                                    <label for="note-overall-score" style="font-weight: 800;">
                                        "종합 점수 (100점 만점)"
                                    </label>
                                    <input
                                        id="note-overall-score"
                                        type="number"
                                        min="0"
                                        max="100"
                                        step="0.5"
                                        class="inline-input-sm"
                                        prop:value=move || format!("{:.1}", scores.get().overall_score)
                                        on:input=move |ev| {
                                            if let Ok(v) = event_target_value(&ev).parse::<f64>() {
                                                scores.update(|s| s.overall_score = v.clamp(0.0, 100.0));
                                            }
                                        }
                                    />
                                </div>
                                <input
                                    type="range"
                                    min="0"
                                    max="100"
                                    step="0.5"
                                    aria-label="종합 점수"
                                    prop:value=move || format!("{:.1}", scores.get().overall_score)
                                    on:input=move |ev| {
                                        if let Ok(v) = event_target_value(&ev).parse::<f64>() {
                                            scores.update(|s| s.overall_score = v);
                                        }
                                    }
                                />
                            </div>

                            <div class="score-grid">
                                <ScoreSlider
                                    label="산미 (Acidity)"
                                    value=Signal::derive(move || scores.get().acidity)
                                    on_change=Callback::new(move |v| scores.update(|s| s.acidity = v))
                                />
                                <ScoreSlider
                                    label="단맛 (Sweetness)"
                                    value=Signal::derive(move || scores.get().sweetness)
                                    on_change=Callback::new(move |v| scores.update(|s| s.sweetness = v))
                                />
                                <ScoreSlider
                                    label="쓴맛 (Bitterness)"
                                    value=Signal::derive(move || scores.get().bitterness)
                                    on_change=Callback::new(move |v| scores.update(|s| s.bitterness = v))
                                />
                            </div>
                        </div>
                        {move || view! { <RadarChart scores=scores.get() /> }}
                    </div>

                    <div class="form-grid">
                        <div class="field">
                            <div class="row-between">
                                <label for="note-tasting">"향미 노트"</label>
                                <button type="button" class="btn btn-sm" on:click=open_wheel_modal>
                                    "플레이버 휠에서 선택"
                                </button>
                            </div>
                            <textarea
                                id="note-tasting"
                                placeholder="예: 자스민, 복숭아, 꿀..."
                                prop:value=move || tasting_notes.get()
                                on:input=move |ev| tasting_notes.set(event_target_value(&ev))
                            ></textarea>
                        </div>
                        <div class="field">
                            <label for="note-cupping-memo">"커핑 메모"</label>
                            <textarea
                                id="note-cupping-memo"
                                placeholder="느낀 점, 여운, 다음 브루잉 아이디어 등..."
                                prop:value=move || cupping_memo.get()
                                on:input=move |ev| cupping_memo.set(event_target_value(&ev))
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
                                    let grind_label = match note.actual_micron {
                                        Some(m) => format!("{} ({m}µm)", note.grinder_setting),
                                        None => note.grinder_setting.clone(),
                                    };
                                    let equip_meta = [note.actual_grinder.clone(), note.actual_filter.clone()]
                                        .into_iter()
                                        .flatten()
                                        .collect::<Vec<_>>()
                                        .join(" · ");
                                    let metrics_view = recipe.map(|r| {
                                        let m = note.metrics(r);
                                        view! {
                                            <div class="metric-strip">
                                                <span class="metric-chip positive">
                                                    {format!("실제 비율 {}", note.actual_ratio_formatted())}
                                                </span>
                                                {note.actual_yield_g.map(|y| view! {
                                                    <span class="metric-chip positive">
                                                        {match note.yield_ratio_formatted() {
                                                            Some(yr) => format!("추출량 {y:.1}g ({yr})"),
                                                            None => format!("추출량 {y:.1}g"),
                                                        }}
                                                    </span>
                                                })}
                                                <span class="metric-chip warn">
                                                    {format!("커피 오차 {}", format_signed_diff_g(m.coffee_diff_g))}
                                                </span>
                                                <span class="metric-chip warn">
                                                    {format!("물량 오차 {}", format_signed_diff_g(m.water_diff_g))}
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
                                                                grind_label,
                                                                note.water_temp_c,
                                                                note.total_time_sec.map(|t| format!(" · {}", format_duration_mmss(t))).unwrap_or_default()
                                                            )}
                                                        </p>
                                                        {(!equip_meta.is_empty()).then(|| view! {
                                                            <p class="card-meta" style="margin: 0.1rem 0 0;">{equip_meta}</p>
                                                        })}
                                                    </div>
                                                    <div class="row">
                                                        {note.roast_date.map(|d| view! { <span class="metric-chip">{format!("로스팅 {d}")}</span> })}
                                                        <span class="metric-chip">{note.brewed_at.format("%Y-%m-%d").to_string()}</span>
                                                    </div>
                                                </div>

                                                {note.roastery.map(|ro| view! {
                                                    <p class="card-meta" style="margin: 0;">{format!("로스터리: {ro}")}</p>
                                                })}

                                                {metrics_view}

                                                {note.tasting_notes.map(|tn| view! {
                                                    <p style="margin: 0;"><strong>"향미: "</strong>{tn}</p>
                                                })}

                                                {note.cupping_memo.map(|cm| view! {
                                                    <p class="card-meta" style="margin: 0;"><strong>"커핑 메모: "</strong>{cm}</p>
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
                                                                "'{bean_for_del}' 커핑 노트를 삭제하시겠습니까?"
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

            <dialog
                node_ref=wheel_dialog_ref
                class="confirm-dialog wheel-dialog"
                aria-labelledby="wheel-dialog-title"
            >
                <div class="row-between">
                    <h1 id="wheel-dialog-title">"플레이버 휠에서 향미 선택"</h1>
                    <button type="button" class="btn btn-sm" on:click=move |_| close_wheel_modal(false)>
                        "닫기"
                    </button>
                </div>
                <div class="metric-strip">
                    {move || {
                        let list = wheel_selected.get();
                        if list.is_empty() {
                            view! { <span class="hint">"아래 휠이나 검색에서 향미를 클릭해 추가하세요."</span> }.into_any()
                        } else {
                            list.into_iter()
                                .map(|item| {
                                    let rm = item.clone();
                                    view! {
                                        <button
                                            type="button"
                                            class="chip-btn active"
                                            on:click=move |_| toggle_wheel_note.run(rm.clone())
                                        >
                                            {format!("{item} ×")}
                                        </button>
                                    }
                                })
                                .collect_view()
                                .into_any()
                        }
                    }}
                </div>
                <FlavorWheelExplorer
                    selected_notes=wheel_selected
                    on_toggle_note=toggle_wheel_note
                />
                <div class="dialog-actions">
                    <button type="button" class="btn" on:click=move |_| close_wheel_modal(false)>
                        "취소"
                    </button>
                    <button type="button" class="btn btn-primary" on:click=move |_| close_wheel_modal(true)>
                        "선택 향미 적용"
                    </button>
                </div>
            </dialog>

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
