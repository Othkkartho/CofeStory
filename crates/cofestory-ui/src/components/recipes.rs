use cofestory_core::{
    CreateRecipeRequest, DripperShape, EquipmentItem, EquipmentKind, GrindSpec, PourStep, Recipe,
    SwitchState, UpdateRecipeRequest,
};
use leptos::prelude::*;
use uuid::Uuid;

use crate::api::ApiClient;
use crate::components::combobox::{ComboBox, ComboOption};
use crate::components::confirm_dialog::ConfirmDialog;

#[derive(Debug, Clone)]
struct PourRowDraft {
    key: u64,
    water_g: String,
    interval_sec: String,
    agitate: bool,
    agitation_note: String,
    switch_state: SwitchState,
    switch_open_after_sec: String,
    water_temp_c: String,
}

#[component]
pub fn RecipesView(
    api: RwSignal<ApiClient>,
    recipes: RwSignal<Vec<Recipe>>,
    equipment: RwSignal<Vec<EquipmentItem>>,
    on_reload: Callback<()>,
    on_notify: Callback<(String, bool)>,
    on_clear_notify: Callback<()>,
    on_start_brew: Callback<Uuid>,
) -> impl IntoView {
    let search_q = RwSignal::new(String::new());
    let editing_id = RwSignal::new(Option::<Uuid>::None);
    let template_id = RwSignal::new(String::new());
    let show_form = RwSignal::new(false);
    let saving = RwSignal::new(false);

    let name = RwSignal::new(String::new());
    let grinder = RwSignal::new(String::new());
    let dripper = RwSignal::new(String::new());
    let filter = RwSignal::new(String::new());
    let is_switch_dripper = RwSignal::new(false);

    let grind_min_setting = RwSignal::new(String::new());
    let grind_max_setting = RwSignal::new(String::new());
    let grind_min_micron = RwSignal::new(String::new());
    let grind_max_micron = RwSignal::new(String::new());

    let temp_min_c = RwSignal::new(String::new());
    let temp_max_c = RwSignal::new(String::new());

    let ref_coffee_g = RwSignal::new("16".to_string());
    let ref_yield_min_g = RwSignal::new(String::new());
    let ref_yield_max_g = RwSignal::new(String::new());
    let memo = RwSignal::new(String::new());
    let next_row_key = RwSignal::new(5u64);
    let pours = RwSignal::new(default_pour_drafts());

    let (confirm_open, set_confirm_open) = signal(false);
    let (confirm_title, set_confirm_title) = signal(String::new());
    let (confirm_message, set_confirm_message) = signal(String::new());
    let delete_target = RwSignal::new(Option::<Uuid>::None);

    let grinder_options = Signal::derive(move || {
        equipment
            .get()
            .into_iter()
            .filter(|e| e.kind == EquipmentKind::Grinder)
            .map(|g| ComboOption {
                value: g.name,
                badge: None,
            })
            .collect::<Vec<_>>()
    });

    let dripper_options = Signal::derive(move || {
        equipment
            .get()
            .into_iter()
            .filter(|e| e.kind == EquipmentKind::Dripper)
            .map(|d| {
                let mut tags = Vec::new();
                if let Some(shape) = d.dripper_shape {
                    tags.push(shape.short_label_ko());
                }
                if d.is_switch {
                    tags.push("스위치");
                }
                ComboOption {
                    value: d.name,
                    badge: (!tags.is_empty()).then(|| tags.join(" · ")),
                }
            })
            .collect::<Vec<_>>()
    });

    let selected_dripper_shape = Memo::new(move |_| {
        let current = dripper.get().trim().to_lowercase();
        if current.is_empty() {
            return None;
        }
        equipment
            .get()
            .into_iter()
            .find(|e| e.kind == EquipmentKind::Dripper && e.name.trim().to_lowercase() == current)
            .and_then(|d| d.dripper_shape)
    });

    let filter_options = Signal::derive(move || {
        let shape_opt = selected_dripper_shape.get();
        equipment
            .get()
            .into_iter()
            .filter(|e| e.kind == EquipmentKind::Filter)
            .filter(|f| match shape_opt {
                Some(d_shape) => d_shape.accepts_filter(f.filter_shape),
                None => true,
            })
            .map(|f| ComboOption {
                value: f.name,
                badge: f.filter_shape.map(|s| s.label_ko().to_string()),
            })
            .collect::<Vec<_>>()
    });

    let filter_hint = Signal::derive(move || match selected_dripper_shape.get() {
        Some(DripperShape::Cone) => "콘 드리퍼 호환 필터(콘 필터)만 표시됩니다.".to_string(),
        Some(DripperShape::FlatBottom) => {
            "플랫바텀 드리퍼 호환 필터(플랫바텀 필터)만 표시됩니다.".to_string()
        }
        Some(DripperShape::Hybrid) => {
            "하이브리드 드리퍼 호환 필터(콘·플랫바텀)가 표시됩니다.".to_string()
        }
        None => String::new(),
    });

    let on_dripper_select = Callback::new(move |val: String| {
        let matched = equipment
            .get_untracked()
            .into_iter()
            .find(|e| e.kind == EquipmentKind::Dripper && e.name.eq_ignore_ascii_case(val.trim()));
        if let Some(d) = matched {
            is_switch_dripper.set(d.is_switch);
            // If current filter is incompatible with the chosen dripper shape, clear it gently.
            if let Some(d_shape) = d.dripper_shape {
                let current_filter = filter.get_untracked().trim().to_lowercase();
                if !current_filter.is_empty()
                    && let Some(f_item) = equipment.get_untracked().into_iter().find(|e| {
                        e.kind == EquipmentKind::Filter
                            && e.name.trim().to_lowercase() == current_filter
                    })
                    && !d_shape.accepts_filter(f_item.filter_shape)
                {
                    filter.set(String::new());
                }
            }
        }
    });

    let fill_from_recipe = move |recipe: Recipe| {
        name.set(recipe.name);
        grinder.set(recipe.grinder.unwrap_or_default());
        dripper.set(recipe.dripper);
        filter.set(recipe.filter.unwrap_or_default());
        is_switch_dripper.set(recipe.is_switch_dripper);
        grind_min_setting.set(recipe.grind.min_setting.unwrap_or_default());
        grind_max_setting.set(recipe.grind.max_setting.unwrap_or_default());
        grind_min_micron.set(
            recipe
                .grind
                .min_micron
                .map(|v| v.to_string())
                .unwrap_or_default(),
        );
        grind_max_micron.set(
            recipe
                .grind
                .max_micron
                .map(|v| v.to_string())
                .unwrap_or_default(),
        );
        temp_min_c.set(
            recipe
                .water_temp_min_c
                .map(format_input_num)
                .unwrap_or_default(),
        );
        temp_max_c.set(
            recipe
                .water_temp_max_c
                .map(format_input_num)
                .unwrap_or_default(),
        );
        ref_coffee_g.set(format_input_num(recipe.ref_coffee_g));
        ref_yield_min_g.set(recipe.ref_yield_g.map(format_input_int).unwrap_or_default());
        ref_yield_max_g.set(
            recipe
                .ref_yield_max_g
                .map(format_input_int)
                .unwrap_or_default(),
        );
        memo.set(recipe.memo.unwrap_or_default());
        let rows: Vec<PourRowDraft> = recipe
            .pours
            .into_iter()
            .enumerate()
            .map(|(i, p)| PourRowDraft {
                key: i as u64 + 1,
                water_g: format_input_num(p.water_g),
                interval_sec: p.interval_sec.to_string(),
                agitate: p.agitate,
                agitation_note: p.agitation_note.unwrap_or_default(),
                switch_state: p.switch_state.unwrap_or(SwitchState::Open),
                switch_open_after_sec: p
                    .switch_open_after_sec
                    .map(|v| v.to_string())
                    .unwrap_or_default(),
                water_temp_c: p.water_temp_c.map(format_input_num).unwrap_or_default(),
            })
            .collect();
        next_row_key.set(rows.len() as u64 + 1);
        pours.set(rows);
    };

    let open_create = move |_| {
        on_clear_notify.run(());
        editing_id.set(None);
        template_id.set(String::new());
        name.set(String::new());
        grinder.set(String::new());
        dripper.set(String::new());
        filter.set(String::new());
        is_switch_dripper.set(false);
        grind_min_setting.set(String::new());
        grind_max_setting.set(String::new());
        grind_min_micron.set(String::new());
        grind_max_micron.set(String::new());
        temp_min_c.set(String::new());
        temp_max_c.set(String::new());
        ref_coffee_g.set("16".to_string());
        ref_yield_min_g.set(String::new());
        ref_yield_max_g.set(String::new());
        memo.set(String::new());
        pours.set(default_pour_drafts());
        next_row_key.set(5);
        show_form.set(true);
    };

    let open_edit = move |recipe: Recipe| {
        on_clear_notify.run(());
        editing_id.set(Some(recipe.id));
        template_id.set(String::new());
        fill_from_recipe(recipe);
        show_form.set(true);
    };

    let open_duplicate = move |recipe: Recipe| {
        on_clear_notify.run(());
        editing_id.set(None);
        template_id.set(recipe.id.to_string());
        fill_from_recipe(recipe);
        show_form.set(true);
        on_notify.run((
            "레시피 내용을 불러왔습니다. 수정할 부분만 변경해 등록하세요.".to_string(),
            false,
        ));
    };

    let close_editor = move |_| {
        on_clear_notify.run(());
        show_form.set(false);
    };

    let add_pour = move |_| {
        let key = next_row_key.get_untracked();
        next_row_key.set(key + 1);
        pours.update(|list| {
            list.push(PourRowDraft {
                key,
                water_g: "60".to_string(),
                interval_sec: "45".to_string(),
                agitate: false,
                agitation_note: String::new(),
                switch_state: SwitchState::Open,
                switch_open_after_sec: String::new(),
                water_temp_c: String::new(),
            });
        });
    };

    let preview_summary = Memo::new(move |_| {
        let coffee = ref_coffee_g.get().trim().parse::<f64>().unwrap_or(0.0);
        let y_min = ref_yield_min_g
            .get()
            .trim()
            .parse::<u32>()
            .ok()
            .filter(|&y| y > 0);
        let y_max = ref_yield_max_g
            .get()
            .trim()
            .parse::<u32>()
            .ok()
            .filter(|&y| y > 0);
        let list = pours.get();
        let total_water: f64 = list
            .iter()
            .map(|row| row.water_g.trim().parse::<f64>().unwrap_or(0.0))
            .sum();
        let ratio = if coffee > 0.0 {
            format!("1 : {:.1}", total_water / coffee)
        } else {
            "-".to_string()
        };
        let yield_label = match (y_min, y_max) {
            (Some(a), Some(b)) if a != b => {
                if coffee > 0.0 {
                    format!(
                        "기준 추출량 {a}~{b}g (1 : {:.1}~{:.1})",
                        f64::from(a) / coffee,
                        f64::from(b) / coffee
                    )
                } else {
                    format!("기준 추출량 {a}~{b}g")
                }
            }
            (Some(y), _) | (None, Some(y)) => {
                if coffee > 0.0 {
                    format!("기준 추출량 {y}g (1 : {:.1})", f64::from(y) / coffee)
                } else {
                    format!("기준 추출량 {y}g")
                }
            }
            (None, None) => String::new(),
        };
        let yield_opt = (!yield_label.is_empty()).then_some(yield_label);
        (total_water, ratio, list.len(), yield_opt)
    });

    let handle_submit = move |ev: leptos::ev::SubmitEvent| {
        ev.prevent_default();
        if saving.get_untracked() {
            return;
        }

        let coffee_val = match ref_coffee_g.get_untracked().trim().parse::<f64>() {
            Ok(v) if v > 0.0 && v.is_finite() => v,
            _ => {
                on_notify.run(("기준 커피 양은 0보다 큰 숫자여야 합니다.".to_string(), true));
                return;
            }
        };

        let yield_min_opt = match parse_opt_u32(&ref_yield_min_g.get_untracked()) {
            Ok(Some(0)) | Err(_) => {
                on_notify.run((
                    "기준 최종 추출량은 1 이상의 정수여야 합니다.".to_string(),
                    true,
                ));
                return;
            }
            Ok(v) => v.map(f64::from),
        };
        let yield_max_opt = match parse_opt_u32(&ref_yield_max_g.get_untracked()) {
            Ok(Some(0)) | Err(_) => {
                on_notify.run((
                    "기준 최종 추출량은 1 이상의 정수여야 합니다.".to_string(),
                    true,
                ));
                return;
            }
            Ok(v) => v.map(f64::from),
        };
        if let (Some(lo), Some(hi)) = (yield_min_opt, yield_max_opt)
            && lo > hi
        {
            on_notify.run((
                "기준 최종 추출량의 최소값은 최대값보다 클 수 없습니다.".to_string(),
                true,
            ));
            return;
        }

        let min_micron = match parse_opt_u32(&grind_min_micron.get_untracked()) {
            Ok(v) => v,
            Err(_) => {
                on_notify.run(("최소 마이크론은 정수(µm)여야 합니다.".to_string(), true));
                return;
            }
        };
        let max_micron = match parse_opt_u32(&grind_max_micron.get_untracked()) {
            Ok(v) => v,
            Err(_) => {
                on_notify.run(("최대 마이크론은 정수(µm)여야 합니다.".to_string(), true));
                return;
            }
        };
        let t_min = match parse_opt_f64(&temp_min_c.get_untracked()) {
            Ok(v) => v,
            Err(_) => {
                on_notify.run(("최소 물 온도는 숫자여야 합니다.".to_string(), true));
                return;
            }
        };
        let t_max = match parse_opt_f64(&temp_max_c.get_untracked()) {
            Ok(v) => v,
            Err(_) => {
                on_notify.run(("최대 물 온도는 숫자여야 합니다.".to_string(), true));
                return;
            }
        };

        let switch_enabled = is_switch_dripper.get_untracked();
        let mut steps = Vec::new();
        for (idx, row) in pours.get_untracked().into_iter().enumerate() {
            let water_g = match row.water_g.trim().parse::<f64>() {
                Ok(v) if v > 0.0 && v.is_finite() => v,
                _ => {
                    on_notify.run((
                        format!("{}차 물량은 0보다 큰 숫자여야 합니다.", idx + 1),
                        true,
                    ));
                    return;
                }
            };
            let interval_sec = if idx == 0 {
                0
            } else {
                match row.interval_sec.trim().parse::<u32>() {
                    Ok(v) => v,
                    Err(_) => {
                        on_notify.run((
                            format!("{}차 시간 간격은 0 이상의 정수(초)여야 합니다.", idx + 1),
                            true,
                        ));
                        return;
                    }
                }
            };
            let step_temp = match parse_opt_f64(&row.water_temp_c) {
                Ok(v) => v,
                Err(_) => {
                    on_notify.run((
                        format!("{}차 구간 물 온도는 숫자여야 합니다.", idx + 1),
                        true,
                    ));
                    return;
                }
            };
            let open_after = if switch_enabled && row.switch_state == SwitchState::Closed {
                match parse_opt_u32(&row.switch_open_after_sec) {
                    Ok(v) => v,
                    Err(_) => {
                        on_notify.run((
                            format!("{}차 스위치 오픈 시간은 정수(초)여야 합니다.", idx + 1),
                            true,
                        ));
                        return;
                    }
                }
            } else {
                None
            };
            let step_order = match u8::try_from(idx + 1) {
                Ok(o) => o,
                Err(_) => {
                    on_notify.run(("차수는 최대 255차까지 지원합니다.".to_string(), true));
                    return;
                }
            };
            steps.push(PourStep {
                step_order,
                water_g,
                interval_sec,
                agitate: row.agitate,
                agitation_note: non_empty(row.agitation_note),
                switch_state: if switch_enabled {
                    Some(row.switch_state)
                } else {
                    None
                },
                switch_open_after_sec: open_after,
                water_temp_c: step_temp,
            });
        }

        let grind = GrindSpec {
            min_setting: non_empty(grind_min_setting.get_untracked()),
            max_setting: non_empty(grind_max_setting.get_untracked()),
            min_micron,
            max_micron,
        };
        let target_id = editing_id.get_untracked();
        let client = api.get_untracked();
        let name_val = name.get_untracked();
        let grinder_opt = non_empty(grinder.get_untracked());
        let dripper_val = dripper.get_untracked();
        let filter_opt = non_empty(filter.get_untracked());
        let memo_opt = non_empty(memo.get_untracked());

        saving.set(true);
        leptos::task::spawn_local(async move {
            let result = match target_id {
                None => client
                    .create_recipe(&CreateRecipeRequest {
                        name: name_val,
                        grinder: grinder_opt,
                        dripper: dripper_val,
                        filter: filter_opt,
                        is_switch_dripper: switch_enabled,
                        grind,
                        water_temp_min_c: t_min,
                        water_temp_max_c: t_max,
                        ref_coffee_g: coffee_val,
                        ref_yield_g: yield_min_opt,
                        ref_yield_max_g: yield_max_opt,
                        pours: steps,
                        memo: memo_opt,
                    })
                    .await
                    .map(|_| "레시피를 저장했습니다. 새 기물명은 기물 관리에 자동 등록되었습니다."),
                Some(id) => client
                    .update_recipe(
                        id,
                        &UpdateRecipeRequest {
                            name: name_val,
                            grinder: grinder_opt,
                            dripper: dripper_val,
                            filter: filter_opt,
                            is_switch_dripper: switch_enabled,
                            grind,
                            water_temp_min_c: t_min,
                            water_temp_max_c: t_max,
                            ref_coffee_g: coffee_val,
                            ref_yield_g: yield_min_opt,
                            ref_yield_max_g: yield_max_opt,
                            pours: steps,
                            memo: memo_opt,
                        },
                    )
                    .await
                    .map(|_| "레시피를 수정했습니다."),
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

    let filtered_recipes = Memo::new(move |_| {
        let q = search_q.get().trim().to_lowercase();
        recipes
            .get()
            .into_iter()
            .filter(|r| {
                q.is_empty()
                    || r.name.to_lowercase().contains(&q)
                    || r.dripper.to_lowercase().contains(&q)
                    || r.grinder
                        .as_deref()
                        .unwrap_or("")
                        .to_lowercase()
                        .contains(&q)
                    || r.filter
                        .as_deref()
                        .unwrap_or("")
                        .to_lowercase()
                        .contains(&q)
                    || r.memo.as_deref().unwrap_or("").to_lowercase().contains(&q)
            })
            .collect::<Vec<_>>()
    });

    let on_confirm_delete = Callback::new(move |()| {
        if let Some(id) = delete_target.get_untracked() {
            let client = api.get_untracked();
            leptos::task::spawn_local(async move {
                match client.delete_recipe(id).await {
                    Ok(()) => {
                        on_notify.run(("레시피를 삭제(소프트 삭제)했습니다.".to_string(), false));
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
            <Show
                when=move || show_form.get()
                fallback=move || view! {
                    <div class="page-header">
                        <div>
                            <h1>"고정 레시피"</h1>
                            <p>"기물 호환 선택/자동 등록, 분쇄도·온도 범위, 기준 추출량, 교반·스위치·구간 온도를 관리합니다."</p>
                        </div>
                        <button type="button" class="btn btn-primary" on:click=open_create>
                            "+ 새 레시피"
                        </button>
                    </div>

                    <search>
                        <form class="filter-bar" autocomplete="off" on:submit=move |ev| ev.prevent_default()>
                            <div class="field grow">
                                <label for="recipe-search">"레시피 검색"</label>
                                <input
                                    id="recipe-search"
                                    name="q"
                                    type="search"
                                    autocomplete="off"
                                    placeholder="레시피명, 드리퍼, 그라인더, 필터로 검색..."
                                    prop:value=move || search_q.get()
                                    on:input=move |ev| search_q.set(event_target_value(&ev))
                                />
                            </div>
                        </form>
                    </search>

                    {move || {
                        let items = filtered_recipes.get();
                        if items.is_empty() {
                            view! {
                                <div class="empty-state">
                                    <p>"등록된 레시피가 없습니다. 새 레시피를 추가해 브루잉 기록을 시작해 보세요."</p>
                                </div>
                            }
                            .into_any()
                        } else {
                            view! {
                                <div class="card-grid">
                                    {items
                                        .into_iter()
                                        .map(|recipe| {
                                            let recipe_for_edit = recipe.clone();
                                            let recipe_for_dup = recipe.clone();
                                            let recipe_id = recipe.id;
                                            let recipe_name_for_del = recipe.name.clone();
                                            let total_water = recipe.ref_total_water_g();
                                            let ratio = recipe.ref_ratio_formatted();
                                            let ref_yield_range = recipe.ref_yield_range_formatted();
                                            let ref_yield_ratio = recipe.ref_yield_ratio_formatted();
                                            let summary = recipe.pour_summary();
                                            let grind_summary = recipe.grind.summary();
                                            let temp_summary = recipe.temp_range_formatted();
                                            let has_agitation = recipe.pours.iter().any(|p| p.agitate);
                                            let has_step_temp = recipe.pours.iter().any(|p| p.water_temp_c.is_some());
                                            let meta_parts = [
                                                Some(recipe.dripper.clone()),
                                                recipe.grinder.clone(),
                                                recipe.filter.clone(),
                                            ]
                                            .into_iter()
                                            .flatten()
                                            .collect::<Vec<_>>()
                                            .join(" · ");
                                            view! {
                                                <article class="card stack">
                                                    <div>
                                                        <div class="row-between">
                                                            <h2 class="card-title">{recipe.name}</h2>
                                                            {recipe.is_switch_dripper.then(|| view! {
                                                                <span class="metric-chip positive">"스위치"</span>
                                                            })}
                                                        </div>
                                                        <p class="card-meta" style="margin: 0.2rem 0 0;">{meta_parts}</p>
                                                    </div>

                                                    <div class="metric-strip">
                                                        <span class="metric-chip">{format!("원두 {:.1}g", recipe.ref_coffee_g)}</span>
                                                        <span class="metric-chip">{format!("물 {total_water:.1}g")}</span>
                                                        <span class="metric-chip positive">{ratio}</span>
                                                        {ref_yield_range.map(|yr_text| view! {
                                                            <span class="metric-chip positive">
                                                                {match ref_yield_ratio {
                                                                    Some(yr) => format!("추출량 {yr_text} ({yr})"),
                                                                    None => format!("추출량 {yr_text}"),
                                                                }}
                                                            </span>
                                                        })}
                                                        {temp_summary.map(|t| view! { <span class="metric-chip">{format!("온도 {t}")}</span> })}
                                                        {grind_summary.map(|g| view! { <span class="metric-chip">{format!("분쇄 {g}")}</span> })}
                                                        {has_agitation.then(|| view! { <span class="metric-chip warn">"교반 포함"</span> })}
                                                        {has_step_temp.then(|| view! { <span class="metric-chip warn">"구간 온도 변경"</span> })}
                                                    </div>

                                                    <p class="pour-summary">{summary}</p>

                                                    {recipe.memo.map(|m| view! {
                                                        <p class="card-meta" style="margin: 0;">{m}</p>
                                                    })}

                                                    <div class="row" style="margin-block-start: auto;">
                                                        <button
                                                            type="button"
                                                            class="btn btn-primary btn-sm"
                                                            on:click=move |_| on_start_brew.run(recipe_id)
                                                        >
                                                            "브루잉 시작"
                                                        </button>
                                                        <button
                                                            type="button"
                                                            class="btn btn-sm"
                                                            on:click=move |_| open_duplicate(recipe_for_dup.clone())
                                                        >
                                                            "복제"
                                                        </button>
                                                        <button
                                                            type="button"
                                                            class="btn btn-sm"
                                                            on:click=move |_| open_edit(recipe_for_edit.clone())
                                                        >
                                                            "수정"
                                                        </button>
                                                        <button
                                                            type="button"
                                                            class="btn btn-sm btn-danger"
                                                            on:click=move |_| {
                                                                delete_target.set(Some(recipe_id));
                                                                set_confirm_title.set("레시피 삭제".to_string());
                                                                set_confirm_message.set(format!(
                                                                    "'{recipe_name_for_del}' 레시피를 삭제하시겠습니까?"
                                                                ));
                                                                set_confirm_open.set(true);
                                                            }
                                                        >
                                                            "삭제"
                                                        </button>
                                                    </div>
                                                </article>
                                            }
                                        })
                                        .collect_view()}
                                </div>
                            }
                            .into_any()
                        }
                    }}
                }
            >
                <div class="editor-header">
                    <div>
                        <h1>{move || if editing_id.get().is_some() { "레시피 수정" } else { "새 레시피 등록" }}</h1>
                        <p>"고정 기물과 분쇄도·물 온도·차수별 추출 조건을 입력합니다."</p>
                    </div>
                    <button type="button" class="btn" on:click=close_editor>
                        "← 목록으로"
                    </button>
                </div>

                <form class="card stack" autocomplete="off" on:submit=handle_submit>
                    <Show when=move || editing_id.get().is_none() && !recipes.get().is_empty()>
                        <div class="template-bar">
                            <div class="field grow">
                                <label for="recipe-template-select">"기존 레시피 불러오기 (템플릿)"</label>
                                <select
                                    id="recipe-template-select"
                                    prop:value=move || template_id.get()
                                    on:change=move |ev| template_id.set(event_target_value(&ev))
                                >
                                    <option value="">"불러올 레시피 선택..."</option>
                                    {move || recipes.get().into_iter().map(|r| {
                                        let id_s = r.id.to_string();
                                        let label = format!("{} ({})", r.name, r.dripper);
                                        view! {
                                            <option value=id_s>{label}</option>
                                        }
                                    }).collect_view()}
                                </select>
                            </div>
                            <button
                                type="button"
                                class="btn btn-sm"
                                on:click=move |_| {
                                    let raw = template_id.get_untracked();
                                    let Ok(tid) = Uuid::parse_str(raw.trim()) else {
                                        on_notify.run(("불러올 레시피를 먼저 선택해 주세요.".to_string(), true));
                                        return;
                                    };
                                    if let Some(found) = recipes.get_untracked().into_iter().find(|r| r.id == tid) {
                                        editing_id.set(None);
                                        fill_from_recipe(found);
                                        on_notify.run(("레시피 내용을 불러왔습니다. 수정할 부분만 변경해 등록하세요.".to_string(), false));
                                    }
                                }
                            >
                                "불러오기"
                            </button>
                        </div>
                    </Show>

                    <div class="form-grid-2">
                        <div class="field">
                            <label for="recipe-name">"레시피명 *"</label>
                            <input
                                id="recipe-name"
                                type="text"
                                autocomplete="off"
                                required
                                placeholder="예: V60 4:6 16g"
                                prop:value=move || name.get()
                                on:input=move |ev| name.set(event_target_value(&ev))
                            />
                        </div>
                        <div class="field">
                            <label for="recipe-dripper">"드리퍼 *"</label>
                            <ComboBox
                                id="recipe-dripper"
                                value=dripper
                                options=dripper_options
                                placeholder="검색·선택 또는 새 드리퍼 입력"
                                required=true
                                on_select=on_dripper_select
                            />
                        </div>
                        <div class="field">
                            <label for="recipe-grinder">"그라인더 (선택)"</label>
                            <ComboBox
                                id="recipe-grinder"
                                value=grinder
                                options=grinder_options
                                placeholder="검색·선택 또는 비워두기"
                            />
                        </div>
                        <div class="field">
                            <label for="recipe-filter">"필터 (선택)"</label>
                            <ComboBox
                                id="recipe-filter"
                                value=filter
                                options=filter_options
                                placeholder="검색·선택 또는 비워두기"
                                hint=filter_hint
                            />
                        </div>
                        <div class="field">
                            <label for="recipe-coffee">"기준 커피 양 (g) *"</label>
                            <input
                                id="recipe-coffee"
                                type="number"
                                autocomplete="off"
                                step="0.1"
                                min="0.1"
                                required
                                prop:value=move || ref_coffee_g.get()
                                on:input=move |ev| ref_coffee_g.set(event_target_value(&ev))
                            />
                        </div>
                        <div class="field">
                            <label for="recipe-yield-min">"기준 최종 추출량 (g, 선택)"</label>
                            <div class="range-pair">
                                <input
                                    id="recipe-yield-min"
                                    type="number"
                                    autocomplete="off"
                                    step="1"
                                    min="1"
                                    placeholder="최소"
                                    aria-label="기준 최종 추출량 최소 (g)"
                                    prop:value=move || ref_yield_min_g.get()
                                    on:input=move |ev| ref_yield_min_g.set(event_target_value(&ev))
                                />
                                <span class="time-sep" aria-hidden="true">"~"</span>
                                <input
                                    id="recipe-yield-max"
                                    type="number"
                                    autocomplete="off"
                                    step="1"
                                    min="1"
                                    placeholder="최대"
                                    aria-label="기준 최종 추출량 최대 (g)"
                                    prop:value=move || ref_yield_max_g.get()
                                    on:input=move |ev| ref_yield_max_g.set(event_target_value(&ev))
                                />
                            </div>
                        </div>
                    </div>

                    <label class="checkbox-inline" for="recipe-switch-toggle">
                        <input
                            id="recipe-switch-toggle"
                            type="checkbox"
                            class="checkbox-custom"
                            prop:checked=move || is_switch_dripper.get()
                            on:change=move |ev| is_switch_dripper.set(event_target_checked(&ev))
                        />
                        <span>"스위치 드리퍼 사용 (각 차수별로 스위치 열림/닫힘 및 오픈 시간 설정)"</span>
                    </label>

                    <div class="sub-panel stack">
                        <div class="stack" style="gap: 0.2rem;">
                            <strong>"분쇄도 및 물 온도 범위 (선택)"</strong>
                            <span class="hint-accent">"분쇄도는 사용 그라인더와 상관없이 EK43 또는 코만단테 C40 기준으로 작성해 주세요."</span>
                        </div>
                        <div class="form-grid-3">
                            <div class="field">
                                <label for="grind-min">"분쇄도 (EK43 / C40)"</label>
                                <div class="range-pair">
                                    <input
                                        id="grind-min"
                                        type="text"
                                        autocomplete="off"
                                        placeholder="최소"
                                        aria-label="분쇄도 최소"
                                        prop:value=move || grind_min_setting.get()
                                        on:input=move |ev| grind_min_setting.set(event_target_value(&ev))
                                    />
                                    <span class="time-sep" aria-hidden="true">"~"</span>
                                    <input
                                        id="grind-max"
                                        type="text"
                                        autocomplete="off"
                                        placeholder="최대"
                                        aria-label="분쇄도 최대"
                                        prop:value=move || grind_max_setting.get()
                                        on:input=move |ev| grind_max_setting.set(event_target_value(&ev))
                                    />
                                </div>
                            </div>
                            <div class="field">
                                <label for="micron-min">"마이크론 (µm)"</label>
                                <div class="range-pair">
                                    <input
                                        id="micron-min"
                                        type="number"
                                        autocomplete="off"
                                        min="1"
                                        step="1"
                                        placeholder="최소"
                                        aria-label="마이크론 최소"
                                        prop:value=move || grind_min_micron.get()
                                        on:input=move |ev| grind_min_micron.set(event_target_value(&ev))
                                    />
                                    <span class="time-sep" aria-hidden="true">"~"</span>
                                    <input
                                        id="micron-max"
                                        type="number"
                                        autocomplete="off"
                                        min="1"
                                        step="1"
                                        placeholder="최대"
                                        aria-label="마이크론 최대"
                                        prop:value=move || grind_max_micron.get()
                                        on:input=move |ev| grind_max_micron.set(event_target_value(&ev))
                                    />
                                </div>
                            </div>
                            <div class="field">
                                <label for="temp-min">"물 온도 (°C)"</label>
                                <div class="range-pair">
                                    <input
                                        id="temp-min"
                                        type="number"
                                        autocomplete="off"
                                        step="0.5"
                                        min="0"
                                        max="100"
                                        placeholder="최소"
                                        aria-label="물 온도 최소"
                                        prop:value=move || temp_min_c.get()
                                        on:input=move |ev| temp_min_c.set(event_target_value(&ev))
                                    />
                                    <span class="time-sep" aria-hidden="true">"~"</span>
                                    <input
                                        id="temp-max"
                                        type="number"
                                        autocomplete="off"
                                        step="0.5"
                                        min="0"
                                        max="100"
                                        placeholder="최대"
                                        aria-label="물 온도 최대"
                                        prop:value=move || temp_max_c.get()
                                        on:input=move |ev| temp_max_c.set(event_target_value(&ev))
                                    />
                                </div>
                            </div>
                        </div>
                    </div>

                    <div class="stack">
                        <div class="row-between">
                            <strong>"차수별 물량 · 간격 · 교반 · 스위치 · 온도"</strong>
                            <button type="button" class="btn btn-sm" on:click=add_pour>
                                "+ 차수 추가"
                            </button>
                        </div>
                        <span class="hint">"1차(뜸들이기) 간격은 0초 고정입니다. 교반은 기본 해제 상태이며, 특정 구간에서만 온도를 바꿀 경우 '구간 온도'를 입력하세요."</span>

                        <For
                            each={move || pours.get().into_iter().enumerate().collect::<Vec<_>>()}
                            key={|(_, row)| row.key}
                            children={move |(idx, row)| {
                                let row_key = row.key;
                                let is_first = idx == 0;
                                view! {
                                    <div class="pour-card stack">
                                        <div class="pour-row">
                                            <div class="pour-step-col">
                                                <span class="metric-chip pour-step-badge">{format!("{}차", idx + 1)}</span>
                                            </div>
                                            <div class="field">
                                                <label for=format!("pour-w-{row_key}")>"물량 (g)"</label>
                                                <input
                                                    id=format!("pour-w-{row_key}")
                                                    type="number"
                                                    autocomplete="off"
                                                    step="0.5"
                                                    min="0.5"
                                                    required
                                                    prop:value=move || {
                                                        pours.get().iter().find(|r| r.key == row_key).map(|r| r.water_g.clone()).unwrap_or_default()
                                                    }
                                                    on:input=move |ev| {
                                                        let val = event_target_value(&ev);
                                                        pours.update(|list| {
                                                            if let Some(item) = list.iter_mut().find(|r| r.key == row_key) {
                                                                item.water_g = val;
                                                            }
                                                        });
                                                    }
                                                />
                                            </div>
                                            <div class="field">
                                                <label for=format!("pour-i-{row_key}")>"간격 (초)"</label>
                                                <input
                                                    id=format!("pour-i-{row_key}")
                                                    type="number"
                                                    autocomplete="off"
                                                    step="1"
                                                    min="0"
                                                    disabled=is_first
                                                    prop:value=move || {
                                                        if is_first {
                                                            "0".to_string()
                                                        } else {
                                                            pours.get().iter().find(|r| r.key == row_key).map(|r| r.interval_sec.clone()).unwrap_or_default()
                                                        }
                                                    }
                                                    on:input=move |ev| {
                                                        let val = event_target_value(&ev);
                                                        pours.update(|list| {
                                                            if let Some(item) = list.iter_mut().find(|r| r.key == row_key) {
                                                                item.interval_sec = val;
                                                            }
                                                        });
                                                    }
                                                />
                                            </div>
                                            <div class="field">
                                                <label for=format!("pour-t-{row_key}")>"구간 온도 (°C)"</label>
                                                <input
                                                    id=format!("pour-t-{row_key}")
                                                    type="number"
                                                    autocomplete="off"
                                                    step="0.5"
                                                    min="0"
                                                    max="100"
                                                    placeholder="유지"
                                                    prop:value=move || {
                                                        pours.get().iter().find(|r| r.key == row_key).map(|r| r.water_temp_c.clone()).unwrap_or_default()
                                                    }
                                                    on:input=move |ev| {
                                                        let val = event_target_value(&ev);
                                                        pours.update(|list| {
                                                            if let Some(item) = list.iter_mut().find(|r| r.key == row_key) {
                                                                item.water_temp_c = val;
                                                            }
                                                        });
                                                    }
                                                />
                                            </div>
                                            <button
                                                type="button"
                                                class="btn btn-sm btn-danger"
                                                disabled=move || pours.get().len() <= 1
                                                on:click=move |_| {
                                                    pours.update(|list| {
                                                        if list.len() > 1 {
                                                            list.retain(|r| r.key != row_key);
                                                        }
                                                    });
                                                }
                                            >
                                                "삭제"
                                            </button>
                                        </div>

                                        <div class="row">
                                            <label class="checkbox-inline" for=format!("pour-ag-{row_key}")>
                                                <input
                                                    id=format!("pour-ag-{row_key}")
                                                    type="checkbox"
                                                    class="checkbox-custom"
                                                    prop:checked=move || {
                                                        pours.get().iter().find(|r| r.key == row_key).map(|r| r.agitate).unwrap_or(false)
                                                    }
                                                    on:change=move |ev| {
                                                        let checked = event_target_checked(&ev);
                                                        pours.update(|list| {
                                                            if let Some(item) = list.iter_mut().find(|r| r.key == row_key) {
                                                                item.agitate = checked;
                                                            }
                                                        });
                                                    }
                                                />
                                                <span>"교반 진행"</span>
                                            </label>

                                            <Show when=move || pours.get().iter().find(|r| r.key == row_key).map(|r| r.agitate).unwrap_or(false)>
                                                <input
                                                    type="text"
                                                    class="inline-input"
                                                    autocomplete="off"
                                                    placeholder="교반 방법 (예: 스월링 2회)"
                                                    prop:value=move || {
                                                        pours.get().iter().find(|r| r.key == row_key).map(|r| r.agitation_note.clone()).unwrap_or_default()
                                                    }
                                                    on:input=move |ev| {
                                                        let val = event_target_value(&ev);
                                                        pours.update(|list| {
                                                            if let Some(item) = list.iter_mut().find(|r| r.key == row_key) {
                                                                item.agitation_note = val;
                                                            }
                                                        });
                                                    }
                                                />
                                            </Show>
                                        </div>

                                        <Show when=move || is_switch_dripper.get()>
                                            <div class="row">
                                                <label for=format!("pour-sw-{row_key}") style="font-size: 0.85rem; font-weight: 700;">
                                                    "스위치 상태"
                                                </label>
                                                <select
                                                    id=format!("pour-sw-{row_key}")
                                                    class="inline-select"
                                                    on:change=move |ev| {
                                                        let st = if event_target_value(&ev) == "closed" {
                                                            SwitchState::Closed
                                                        } else {
                                                            SwitchState::Open
                                                        };
                                                        pours.update(|list| {
                                                            if let Some(item) = list.iter_mut().find(|r| r.key == row_key) {
                                                                item.switch_state = st;
                                                            }
                                                        });
                                                    }
                                                >
                                                    <option
                                                        value="open"
                                                        prop:selected=move || pours.get().iter().find(|r| r.key == row_key).map(|r| r.switch_state == SwitchState::Open).unwrap_or(true)
                                                    >
                                                        "열림 (Open)"
                                                    </option>
                                                    <option
                                                        value="closed"
                                                        prop:selected=move || pours.get().iter().find(|r| r.key == row_key).map(|r| r.switch_state == SwitchState::Closed).unwrap_or(false)
                                                    >
                                                        "닫힘 (Closed)"
                                                    </option>
                                                </select>
                                                <Show when=move || pours.get().iter().find(|r| r.key == row_key).map(|r| r.switch_state == SwitchState::Closed).unwrap_or(false)>
                                                    <label for=format!("pour-swo-{row_key}") style="font-size: 0.85rem;">
                                                        "오픈 시점 (초 후)"
                                                    </label>
                                                    <input
                                                        id=format!("pour-swo-{row_key}")
                                                        type="number"
                                                        autocomplete="off"
                                                        min="0"
                                                        step="1"
                                                        class="inline-input-sm"
                                                        placeholder="예: 40"
                                                        prop:value=move || {
                                                            pours.get().iter().find(|r| r.key == row_key).map(|r| r.switch_open_after_sec.clone()).unwrap_or_default()
                                                        }
                                                        on:input=move |ev| {
                                                            let val = event_target_value(&ev);
                                                            pours.update(|list| {
                                                                if let Some(item) = list.iter_mut().find(|r| r.key == row_key) {
                                                                    item.switch_open_after_sec = val;
                                                                }
                                                            });
                                                        }
                                                    />
                                                </Show>
                                            </div>
                                        </Show>
                                    </div>
                                }
                            }}
                        />

                        <div class="metric-strip">
                            {move || {
                                let (total_water, ratio, count, yield_label) = preview_summary.get();
                                view! {
                                    <span class="metric-chip">{format!("총 {count}차")}</span>
                                    <span class="metric-chip">{format!("기준 총 물량: {total_water:.1}g")}</span>
                                    <span class="metric-chip positive">{format!("기준 비율: {ratio}")}</span>
                                    {yield_label.map(|yl| view! {
                                        <span class="metric-chip positive">{yl}</span>
                                    })}
                                }
                            }}
                        </div>
                    </div>

                    <div class="field">
                        <label for="recipe-memo">"메모"</label>
                        <textarea
                            id="recipe-memo"
                            placeholder="푸어 스타일, 주의사항 등..."
                            prop:value=move || memo.get()
                            on:input=move |ev| memo.set(event_target_value(&ev))
                        ></textarea>
                    </div>

                    <div class="row" style="justify-content: flex-end;">
                        <button type="button" class="btn" on:click=close_editor>
                            "취소"
                        </button>
                        <button type="submit" class="btn btn-primary" disabled=move || saving.get()>
                            {move || if saving.get() { "저장 중..." } else { "레시피 저장" }}
                        </button>
                    </div>
                </form>
            </Show>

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

fn default_pour_drafts() -> Vec<PourRowDraft> {
    let mk = |key, water_g: &str, interval_sec: &str| PourRowDraft {
        key,
        water_g: water_g.to_string(),
        interval_sec: interval_sec.to_string(),
        agitate: false,
        agitation_note: String::new(),
        switch_state: SwitchState::Open,
        switch_open_after_sec: String::new(),
        water_temp_c: String::new(),
    };
    vec![
        mk(1, "45", "0"),
        mk(2, "60", "45"),
        mk(3, "60", "45"),
        mk(4, "75", "45"),
    ]
}

fn format_input_num(value: f64) -> String {
    if (value - value.round()).abs() < 1e-6 {
        format!("{:.0}", value.round())
    } else {
        format!("{value:.1}")
    }
}

fn format_input_int(value: f64) -> String {
    format!("{:.0}", value.round())
}

fn non_empty(raw: String) -> Option<String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        None
    } else {
        Some(trimmed.to_string())
    }
}

fn parse_opt_u32(raw: &str) -> Result<Option<u32>, ()> {
    let t = raw.trim();
    if t.is_empty() {
        Ok(None)
    } else {
        t.parse::<u32>().map(Some).map_err(|_| ())
    }
}

fn parse_opt_f64(raw: &str) -> Result<Option<f64>, ()> {
    let t = raw.trim();
    if t.is_empty() {
        Ok(None)
    } else {
        t.parse::<f64>()
            .ok()
            .filter(|v| v.is_finite())
            .map(Some)
            .ok_or(())
    }
}
