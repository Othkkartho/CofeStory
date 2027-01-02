use cofestory_core::{
    AdditiveTiming, BrewStyle, CreateRecipeRequest, DripperShape, EquipmentItem, EquipmentKind,
    GrindSpec, PourMethod, PourSchedulePoint, PourStep, Recipe, RecipeAdditive, RecipeCategory,
    RecipeFieldConfig, RecipeFilterState, RecipeSortBy, SwitchState, UpdateRecipeRequest,
    UserPreferences, WaterRecommendation, WaterRecommendationKind, format_duration_mmss,
    matches_recipe_query, recipe_matches_dripper_type, reorder_custom_ids, sort_recipes,
};
use leptos::prelude::*;
use uuid::Uuid;

use crate::api::ApiClient;
use crate::components::combobox::{ComboBox, ComboOption, SearchableSelect, SelectOption};
use crate::components::confirm_dialog::ConfirmDialog;
use crate::components::info_tip::InfoTip;

/// Dripper type filter choices as `(stored value, label)`.
const DRIPPER_TYPE_FILTERS: [(&str, &str); 5] = [
    ("", "전체 종류"),
    (DripperShape::Cone.as_str(), DripperShape::Cone.label_ko()),
    (
        DripperShape::FlatBottom.as_str(),
        DripperShape::FlatBottom.label_ko(),
    ),
    (
        DripperShape::Hybrid.as_str(),
        DripperShape::Hybrid.label_ko(),
    ),
    ("switch", "스위치 (Switch)"),
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum RecipeFieldCategory {
    Equipment,
    Parameters,
    Pours,
}

impl RecipeFieldCategory {
    const fn title_ko(self) -> &'static str {
        match self {
            Self::Equipment => "기물 · 물 추천 (Equipment & Water)",
            Self::Parameters => "기본 추출 조건 (Brew Parameters)",
            Self::Pours => "차수별 추출 · 타임라인 (Pour Steps)",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum TimeInputMode {
    Single,
    Range,
}

#[derive(Debug, Clone)]
struct PourRowDraft {
    key: u64,
    water_g: String,
    interval_sec: String,
    flow_rate_g_per_sec: String,
    pour_method: String,
    agitate: bool,
    agitation_note: String,
    switch_state: SwitchState,
    switch_open_after_sec: String,
    water_temp_c: String,
}

/// Recipe category filter choices as `(stored value, label)`.
const CATEGORY_FILTERS: [(&str, &str); 3] = [
    ("", "전체"),
    (RecipeCategory::Filter.as_str(), "일반"),
    (
        RecipeCategory::Variation.as_str(),
        RecipeCategory::Variation.label_ko(),
    ),
];

const ADDITIVE_NAME_SUGGESTIONS: [&str; 10] = [
    "우유",
    "오트밀크",
    "두유",
    "연유",
    "생크림",
    "토닉워터",
    "바닐라 시럽",
    "오렌지 주스",
    "유자청",
    "바이패스 물",
];

const ADDITIVE_UNITS: [&str; 5] = ["g", "ml", "스푼", "샷", "개"];

const fn category_form_label(category: RecipeCategory) -> &'static str {
    match category {
        RecipeCategory::Filter => "일반 브루잉",
        RecipeCategory::Variation => "바리에이션",
    }
}

const fn additive_timing_label(timing: AdditiveTiming) -> &'static str {
    match timing {
        AdditiveTiming::BeforeBrew => "추출 전 (서버/컵)",
        AdditiveTiming::AfterBrew => "추출 후 (완성)",
    }
}

fn matches_category_filter(recipe: &Recipe, filter: &str) -> bool {
    match filter.parse::<RecipeCategory>() {
        Ok(RecipeCategory::Filter) => !recipe.is_variation(),
        Ok(RecipeCategory::Variation) => recipe.is_variation(),
        Err(_) => true,
    }
}

/// Editable additive row. Keys are never reused, so rows keep their DOM inputs while edited.
#[derive(Debug, Clone, PartialEq)]
struct AdditiveRowDraft {
    key: u64,
    name: String,
    amount: String,
    unit: String,
    temp_c: String,
    timing: AdditiveTiming,
    note: String,
}

impl AdditiveRowDraft {
    fn blank(key: u64) -> Self {
        Self {
            key,
            name: String::new(),
            amount: String::new(),
            unit: ADDITIVE_UNITS[0].to_string(),
            temp_c: String::new(),
            timing: AdditiveTiming::AfterBrew,
            note: String::new(),
        }
    }

    fn from_additive(key: u64, additive: RecipeAdditive) -> Self {
        Self {
            key,
            name: additive.name,
            // `to_string` keeps the exact value, so saving an untouched row never rounds it.
            amount: additive.amount.to_string(),
            unit: additive.unit,
            temp_c: additive.temp_c.map(|t| t.to_string()).unwrap_or_default(),
            timing: additive.timing,
            note: additive.note.unwrap_or_default(),
        }
    }

    /// Validates the row. `position` is its 1-based number used in error messages.
    fn parse(&self, position: usize) -> Result<RecipeAdditive, String> {
        let name = self.name.trim();
        if name.is_empty() {
            return Err(format!(
                "바리에이션 재료 {position}의 이름을 입력해 주세요."
            ));
        }
        let amount = match parse_opt_f64(&self.amount) {
            Ok(Some(v)) if v > 0.0 => v,
            _ => {
                return Err(format!("'{name}'의 양은 0보다 큰 숫자여야 합니다."));
            }
        };
        let temp_c = match parse_opt_f64(&self.temp_c) {
            Ok(None) => None,
            Ok(Some(t)) if (0.0..=100.0).contains(&t) => Some(t),
            _ => {
                return Err(format!("'{name}'의 온도는 0~100 사이의 숫자여야 합니다."));
            }
        };
        Ok(RecipeAdditive {
            name: name.to_string(),
            amount,
            unit: self.unit.clone(),
            temp_c,
            timing: self.timing,
            note: non_empty(self.note.clone()),
        })
    }
}

/// Additives to save: none for a plain recipe, so leftover drafts never turn it into a variation.
fn parse_additive_rows(
    category: RecipeCategory,
    rows: &[AdditiveRowDraft],
) -> Result<Vec<RecipeAdditive>, String> {
    match category {
        RecipeCategory::Filter => Ok(Vec::new()),
        RecipeCategory::Variation => rows
            .iter()
            .enumerate()
            .map(|(idx, row)| row.parse(idx + 1))
            .collect(),
    }
}

/// One-click starting point for a common variation beverage.
struct VariationPreset {
    label: &'static str,
    /// Serving style to switch to, or `None` to keep the current one.
    brew_style: Option<BrewStyle>,
    /// Ice amount filled in only while the field is blank.
    default_ice_g: Option<&'static str>,
    name: &'static str,
    amount: f64,
    unit: &'static str,
    temp_c: Option<f64>,
    timing: AdditiveTiming,
    note: Option<&'static str>,
}

impl VariationPreset {
    fn additive(&self) -> RecipeAdditive {
        RecipeAdditive {
            name: self.name.to_string(),
            amount: self.amount,
            unit: self.unit.to_string(),
            temp_c: self.temp_c,
            timing: self.timing,
            note: self.note.map(str::to_string),
        }
    }
}

const VARIATION_PRESETS: [VariationPreset; 5] = [
    VariationPreset {
        label: "카페오레",
        brew_style: Some(BrewStyle::Hot),
        default_ice_g: None,
        name: "우유",
        amount: 120.0,
        unit: "ml",
        temp_c: Some(60.0),
        timing: AdditiveTiming::AfterBrew,
        note: Some("스팀 또는 따뜻하게"),
    },
    VariationPreset {
        label: "아이스 카페오레",
        brew_style: Some(BrewStyle::Iced),
        default_ice_g: Some("80"),
        name: "우유",
        amount: 120.0,
        unit: "ml",
        temp_c: None,
        timing: AdditiveTiming::AfterBrew,
        note: Some("차갑게"),
    },
    VariationPreset {
        label: "연유 드립",
        brew_style: None,
        default_ice_g: None,
        name: "연유",
        amount: 25.0,
        unit: "g",
        temp_c: None,
        timing: AdditiveTiming::BeforeBrew,
        note: Some("서버/컵 바닥에"),
    },
    VariationPreset {
        label: "드립 토닉",
        brew_style: Some(BrewStyle::Iced),
        default_ice_g: Some("100"),
        name: "토닉워터",
        amount: 120.0,
        unit: "ml",
        temp_c: None,
        timing: AdditiveTiming::BeforeBrew,
        note: None,
    },
    VariationPreset {
        label: "아인슈페너",
        brew_style: None,
        default_ice_g: None,
        name: "생크림",
        amount: 40.0,
        unit: "g",
        temp_c: None,
        timing: AdditiveTiming::AfterBrew,
        note: Some("설탕 약간 올려 휘핑"),
    },
];

#[component]
pub fn RecipesView(
    api: RwSignal<ApiClient>,
    recipes: RwSignal<Vec<Recipe>>,
    equipment: RwSignal<Vec<EquipmentItem>>,
    user_prefs: RwSignal<UserPreferences>,
    prefs_loaded: RwSignal<bool>,
    on_reload: Callback<()>,
    on_notify: Callback<(String, bool)>,
    on_clear_notify: Callback<()>,
    on_start_brew: Callback<Uuid>,
) -> impl IntoView {
    let initial_rf = user_prefs.get_untracked().recipe_filter;
    let search_q = RwSignal::new(initial_rf.search_q);
    let filter_style = RwSignal::new(match initial_rf.filter_style.as_str() {
        "hot" => Some(BrewStyle::Hot),
        "iced" => Some(BrewStyle::Iced),
        _ => None,
    });
    let filter_dripper = RwSignal::new(initial_rf.filter_dripper);
    let filter_dripper_type = RwSignal::new(initial_rf.filter_dripper_type);
    let filter_category = RwSignal::new(initial_rf.filter_category);
    let sort_by = RwSignal::new(initial_rf.sort_by);
    let custom_order = RwSignal::new(initial_rf.custom_order);
    let filter_hydrated = RwSignal::new(prefs_loaded.get_untracked());

    Effect::new(move |_| {
        if prefs_loaded.get() && !filter_hydrated.get_untracked() {
            let rf = user_prefs.get_untracked().recipe_filter;
            let _ = search_q.try_set(rf.search_q);
            let _ = filter_style.try_set(match rf.filter_style.as_str() {
                "hot" => Some(BrewStyle::Hot),
                "iced" => Some(BrewStyle::Iced),
                _ => None,
            });
            let _ = filter_dripper.try_set(rf.filter_dripper);
            let _ = filter_dripper_type.try_set(rf.filter_dripper_type);
            let _ = filter_category.try_set(rf.filter_category);
            let _ = sort_by.try_set(rf.sort_by);
            let _ = custom_order.try_set(rf.custom_order);
            let _ = filter_hydrated.try_set(true);
        }
    });

    Effect::new(move |_| {
        let next_rf = RecipeFilterState {
            search_q: search_q.get(),
            filter_style: filter_style
                .get()
                .map(|s| s.as_str().to_string())
                .unwrap_or_default(),
            filter_dripper: filter_dripper.get(),
            filter_dripper_type: filter_dripper_type.get(),
            filter_category: filter_category.get(),
            sort_by: sort_by.get(),
            custom_order: custom_order.get(),
        };
        if !filter_hydrated.get_untracked() {
            return;
        }
        let mut prefs = user_prefs.get_untracked();
        if prefs.recipe_filter == next_rf {
            return;
        }
        prefs.recipe_filter = next_rf;
        let _ = user_prefs.try_set(prefs.clone());
        let client = api.get_untracked();
        leptos::task::spawn_local(async move {
            let _ = client.save_user_preferences(&prefs).await;
        });
    });

    let editing_id = RwSignal::new(Option::<Uuid>::None);
    let template_id = RwSignal::new(String::new());
    let show_form = RwSignal::new(false);
    let saving = RwSignal::new(false);

    let name = RwSignal::new(String::new());
    let grinder = RwSignal::new(String::new());
    let dripper = RwSignal::new(String::new());
    let filter = RwSignal::new(String::new());
    let brew_style = RwSignal::new(BrewStyle::Hot);
    let recipe_category = RwSignal::new(RecipeCategory::Filter);
    let additives = RwSignal::new(Vec::<AdditiveRowDraft>::new());
    let next_additive_key = StoredValue::new(1u64);
    let take_additive_key = move || {
        let key = next_additive_key.get_value();
        next_additive_key.set_value(key + 1);
        key
    };
    let set_additives = move |list: Vec<RecipeAdditive>| {
        additives.set(
            list.into_iter()
                .map(|a| AdditiveRowDraft::from_additive(take_additive_key(), a))
                .collect(),
        );
    };
    let add_additive = move |_| {
        let row = AdditiveRowDraft::blank(take_additive_key());
        additives.update(|rows| rows.push(row));
    };
    let ice_g = RwSignal::new(String::new());
    let is_switch_dripper = RwSignal::new(false);
    let apply_preset = move |preset: &VariationPreset| {
        recipe_category.set(RecipeCategory::Variation);
        if let Some(style) = preset.brew_style {
            brew_style.set(style);
        }
        if let Some(ice) = preset.default_ice_g
            && ice_g.with_untracked(|v| v.trim().is_empty())
        {
            ice_g.set(ice.to_string());
        }
        set_additives(vec![preset.additive()]);
    };

    let grind_min_setting = RwSignal::new(String::new());
    let grind_max_setting = RwSignal::new(String::new());
    let grind_min_micron = RwSignal::new(String::new());
    let grind_max_micron = RwSignal::new(String::new());

    let temp_min_c = RwSignal::new(String::new());
    let temp_max_c = RwSignal::new(String::new());

    let ref_coffee_g = RwSignal::new("16".to_string());
    let ref_yield_min_g = RwSignal::new(String::new());
    let ref_yield_max_g = RwSignal::new(String::new());
    let time_mode = RwSignal::new(TimeInputMode::Single);
    let time_single_min = RwSignal::new(String::new());
    let time_single_sec = RwSignal::new(String::new());
    let time_min_min = RwSignal::new(String::new());
    let time_min_sec = RwSignal::new(String::new());
    let time_max_min = RwSignal::new(String::new());
    let time_max_sec = RwSignal::new(String::new());
    let total_time_auto_filled = RwSignal::new(false);
    let description = RwSignal::new(String::new());
    let water_rec_kind = RwSignal::new(String::new()); // "" | "ppm" | "blend"
    let water_rec_value = RwSignal::new(String::new());
    let memo = RwSignal::new(String::new());
    let next_row_key = RwSignal::new(5u64);
    let pours = RwSignal::new(default_pour_drafts());

    let detail_recipe = RwSignal::new(Option::<Recipe>::None);
    let detail_dialog_ref = NodeRef::<leptos::html::Dialog>::new();

    let field_editor_dialog_ref = NodeRef::<leptos::html::Dialog>::new();
    let active_field_category = RwSignal::new(Option::<RecipeFieldCategory>::None);

    let open_field_editor = move |cat: RecipeFieldCategory| {
        active_field_category.set(Some(cat));
        if let Some(el) = field_editor_dialog_ref.get() {
            #[cfg(target_arch = "wasm32")]
            {
                let dialog: &web_sys::HtmlDialogElement = &el;
                let _ = dialog.set_attribute("closedby", "any");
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

    let close_field_editor = move || {
        if let Some(el) = field_editor_dialog_ref.get() {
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
        active_field_category.set(None);
    };

    let update_recipe_field_cfg = move |mutate: fn(&mut RecipeFieldConfig, bool), val: bool| {
        let mut prefs = user_prefs.get_untracked();
        mutate(&mut prefs.recipe_fields, val);
        let _ = user_prefs.try_set(prefs.clone());
        let client = api.get_untracked();
        leptos::task::spawn_local(async move {
            if let Err(err) = client.save_user_preferences(&prefs).await {
                on_notify.run((format!("필드 설정 저장 실패: {err}"), true));
            }
        });
    };

    let reset_recipe_field_category = move || {
        let Some(cat) = active_field_category.get_untracked() else {
            return;
        };
        let mut prefs = user_prefs.get_untracked();
        match cat {
            RecipeFieldCategory::Equipment => prefs.recipe_fields.reset_equipment(),
            RecipeFieldCategory::Parameters => prefs.recipe_fields.reset_parameters(),
            RecipeFieldCategory::Pours => prefs.recipe_fields.reset_pours(),
        }
        let _ = user_prefs.try_set(prefs.clone());
        let client = api.get_untracked();
        leptos::task::spawn_local(async move {
            match client.save_user_preferences(&prefs).await {
                Ok(_) => on_notify.run((
                    format!("'{}' 필드 설정을 기본값으로 복원했습니다.", cat.title_ko()),
                    false,
                )),
                Err(err) => on_notify.run((format!("필드 설정 저장 실패: {err}"), true)),
            }
        });
    };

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

    let template_recipe_options = Signal::derive(move || {
        recipes
            .get()
            .into_iter()
            .map(|r| SelectOption {
                id: r.id.to_string(),
                label: r.name,
                badge: Some(format!("{} · {}", r.brew_style.label_ko(), r.dripper)),
            })
            .collect::<Vec<_>>()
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

    let open_detail = move |recipe: Recipe| {
        detail_recipe.set(Some(recipe));
        if let Some(el) = detail_dialog_ref.get() {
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

    let close_detail = move || {
        if let Some(el) = detail_dialog_ref.get() {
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
        detail_recipe.set(None);
    };

    let fill_from_recipe = move |recipe: Recipe| {
        recipe_category.set(if recipe.is_variation() {
            RecipeCategory::Variation
        } else {
            RecipeCategory::Filter
        });
        set_additives(recipe.additives);
        name.set(recipe.name);
        grinder.set(recipe.grinder.unwrap_or_default());
        dripper.set(recipe.dripper);
        filter.set(recipe.filter.unwrap_or_default());
        brew_style.set(recipe.brew_style);
        ice_g.set(recipe.ice_g.map(format_input_num).unwrap_or_default());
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
        ref_yield_min_g.set(recipe.ref_yield_g.map(format_input_num).unwrap_or_default());
        ref_yield_max_g.set(
            recipe
                .ref_yield_max_g
                .map(format_input_num)
                .unwrap_or_default(),
        );
        match (recipe.total_time_min_sec, recipe.total_time_max_sec) {
            (Some(a), Some(b)) if a != b => {
                time_mode.set(TimeInputMode::Range);
                time_single_min.set(String::new());
                time_single_sec.set(String::new());
                let (min_m, min_s) = split_mmss(a);
                let (max_m, max_s) = split_mmss(b);
                time_min_min.set(min_m);
                time_min_sec.set(min_s);
                time_max_min.set(max_m);
                time_max_sec.set(max_s);
            }
            (Some(a), _) | (None, Some(a)) => {
                time_mode.set(TimeInputMode::Single);
                let (m, s) = split_mmss(a);
                time_single_min.set(m);
                time_single_sec.set(s);
                time_min_min.set(String::new());
                time_min_sec.set(String::new());
                time_max_min.set(String::new());
                time_max_sec.set(String::new());
            }
            (None, None) => {
                time_mode.set(TimeInputMode::Single);
                time_single_min.set(String::new());
                time_single_sec.set(String::new());
                time_min_min.set(String::new());
                time_min_sec.set(String::new());
                time_max_min.set(String::new());
                time_max_sec.set(String::new());
            }
        }
        total_time_auto_filled.set(false);
        description.set(recipe.description.unwrap_or_default());
        match recipe.water_recommendation {
            Some(wr) => {
                water_rec_kind.set(wr.kind.as_str().to_string());
                water_rec_value.set(wr.value);
            }
            None => {
                water_rec_kind.set(String::new());
                water_rec_value.set(String::new());
            }
        }
        memo.set(recipe.memo.unwrap_or_default());
        let has_total_time =
            recipe.total_time_min_sec.is_some() || recipe.total_time_max_sec.is_some();
        let total_len = recipe.pours.len();
        let rows: Vec<PourRowDraft> = recipe
            .pours
            .into_iter()
            .enumerate()
            .map(|(i, p)| {
                let is_last = i + 1 == total_len;
                let interval_sec = if is_last && p.interval_sec == 0 && !has_total_time {
                    String::new()
                } else {
                    p.interval_sec.to_string()
                };
                PourRowDraft {
                    key: i as u64 + 1,
                    water_g: format_input_num(p.water_g),
                    interval_sec,
                    flow_rate_g_per_sec: p
                        .flow_rate_g_per_sec
                        .map(format_input_num)
                        .unwrap_or_default(),
                    pour_method: p
                        .pour_method
                        .map(|m| m.as_str().to_string())
                        .unwrap_or_default(),
                    agitate: p.agitate,
                    agitation_note: p.agitation_note.unwrap_or_default(),
                    switch_state: p.switch_state.unwrap_or(SwitchState::Open),
                    switch_open_after_sec: p
                        .switch_open_after_sec
                        .map(|v| v.to_string())
                        .unwrap_or_default(),
                    water_temp_c: p.water_temp_c.map(format_input_num).unwrap_or_default(),
                }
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
        brew_style.set(BrewStyle::Hot);
        recipe_category.set(RecipeCategory::Filter);
        additives.set(Vec::new());
        ice_g.set(String::new());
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
        time_mode.set(TimeInputMode::Single);
        time_single_min.set(String::new());
        time_single_sec.set(String::new());
        time_min_min.set(String::new());
        time_min_sec.set(String::new());
        time_max_min.set(String::new());
        time_max_sec.set(String::new());
        total_time_auto_filled.set(false);
        description.set(String::new());
        water_rec_kind.set(String::new());
        water_rec_value.set(String::new());
        memo.set(String::new());
        pours.set(default_pour_drafts());
        next_row_key.set(5);
        show_form.set(true);
    };

    let open_edit = move |recipe: Recipe| {
        on_clear_notify.run(());
        editing_id.set(Some(recipe.id));
        template_id.set(String::new());
        total_time_auto_filled.set(false);
        fill_from_recipe(recipe);
        show_form.set(true);
    };

    // Live bidirectional auto-fill: when all step intervals (including final wait > 0)
    // are entered and total brew time is blank (or was auto-filled), populate single total time.
    Effect::new(move |_| {
        let is_open = show_form.get();
        let mode = time_mode.get();
        let list = pours.get();
        if !is_open || mode != TimeInputMode::Single {
            return;
        }
        let all_valid = !list.is_empty()
            && list.iter().all(|r| {
                let t = r.interval_sec.trim();
                !t.is_empty() && t.parse::<u32>().is_ok()
            });
        let last_val = list
            .last()
            .and_then(|r| r.interval_sec.trim().parse::<u32>().ok())
            .unwrap_or(0);
        let sum = list
            .iter()
            .filter_map(|r| r.interval_sec.trim().parse::<u32>().ok())
            .fold(0u32, u32::saturating_add);
        let total_empty = time_single_min.get_untracked().trim().is_empty()
            && time_single_sec.get_untracked().trim().is_empty();
        let was_auto = total_time_auto_filled.get_untracked();

        if all_valid && last_val > 0 && sum > 0 && (total_empty || was_auto) {
            let (m, s) = split_mmss(sum);
            let _ = time_single_min.try_set(m);
            let _ = time_single_sec.try_set(s);
            let _ = total_time_auto_filled.try_set(true);
        } else if was_auto {
            let _ = time_single_min.try_set(String::new());
            let _ = time_single_sec.try_set(String::new());
            let _ = total_time_auto_filled.try_set(false);
        }
    });

    let close_editor = move |_| {
        on_clear_notify.run(());
        show_form.set(false);
    };

    let add_pour = move |_| {
        let key = next_row_key.get_untracked();
        next_row_key.set(key + 1);
        pours.update(|list| {
            if let Some(prev_last) = list.last_mut()
                && prev_last.interval_sec.trim().is_empty()
            {
                prev_last.interval_sec = "45".to_string();
            }
            list.push(PourRowDraft {
                key,
                water_g: "60".to_string(),
                interval_sec: String::new(),
                flow_rate_g_per_sec: String::new(),
                pour_method: String::new(),
                agitate: false,
                agitation_note: String::new(),
                switch_state: SwitchState::Open,
                switch_open_after_sec: String::new(),
                water_temp_c: String::new(),
            });
        });
    };

    // Rows that are still incomplete are left out of the live preview.
    let preview_additives = Memo::new(move |_| {
        if recipe_category.get() == RecipeCategory::Filter {
            return Vec::new();
        }
        additives.with(|rows| {
            rows.iter()
                .filter_map(|row| row.parse(0).ok())
                .collect::<Vec<_>>()
        })
    });

    let preview_summary = Memo::new(move |_| {
        let coffee = ref_coffee_g.get().trim().parse::<f64>().unwrap_or(0.0);
        let y_min = ref_yield_min_g
            .get()
            .trim()
            .parse::<f64>()
            .ok()
            .filter(|&y| y.is_finite() && y > 0.0);
        let y_max = ref_yield_max_g
            .get()
            .trim()
            .parse::<f64>()
            .ok()
            .filter(|&y| y.is_finite() && y > 0.0);
        let list = pours.get();
        let total_water: f64 = list
            .iter()
            .map(|row| row.water_g.trim().parse::<f64>().unwrap_or(0.0))
            .sum();
        let style = brew_style.get();
        let ice_opt = if style == BrewStyle::Iced {
            ice_g
                .get()
                .trim()
                .parse::<f64>()
                .ok()
                .filter(|v| v.is_finite() && *v > 0.0)
        } else {
            None
        };
        let total_liquid = total_water + ice_opt.unwrap_or(0.0);
        let ratio = if coffee > 0.0 {
            format!("1 : {:.1}", total_liquid / coffee)
        } else {
            "-".to_string()
        };
        let yield_label = match (y_min, y_max) {
            (Some(a), Some(b)) if (a - b).abs() >= 1e-6 => {
                let a_s = format_input_num(a);
                let b_s = format_input_num(b);
                if coffee > 0.0 {
                    format!(
                        "기준 추출량 {a_s}~{b_s}g (1 : {:.1}~{:.1})",
                        a / coffee,
                        b / coffee
                    )
                } else {
                    format!("기준 추출량 {a_s}~{b_s}g")
                }
            }
            (Some(y), _) | (None, Some(y)) => {
                let y_s = format_input_num(y);
                if coffee > 0.0 {
                    format!("기준 추출량 {y_s}g (1 : {:.1})", y / coffee)
                } else {
                    format!("기준 추출량 {y_s}g")
                }
            }
            (None, None) => String::new(),
        };
        let yield_opt = (!yield_label.is_empty()).then_some(yield_label);
        (
            total_water,
            ice_opt,
            total_liquid,
            ratio,
            list.len(),
            yield_opt,
        )
    });

    let preview_timeline = Memo::new(move |_| {
        let switch_on = is_switch_dripper.get();
        let list = pours.get();
        let total_len = list.len();
        let target_total_sec = match time_mode.get() {
            TimeInputMode::Single => parse_mmss_opt(&time_single_min.get(), &time_single_sec.get())
                .ok()
                .flatten(),
            TimeInputMode::Range => parse_mmss_opt(&time_min_min.get(), &time_min_sec.get())
                .ok()
                .flatten()
                .or_else(|| {
                    parse_mmss_opt(&time_max_min.get(), &time_max_sec.get())
                        .ok()
                        .flatten()
                }),
        };
        let pre_last_sum = list
            .iter()
            .take(total_len.saturating_sub(1))
            .map(|r| r.interval_sec.trim().parse::<u32>().unwrap_or(0))
            .fold(0u32, u32::saturating_add);
        let mut elapsed_sec = 0u32;
        let mut cumulative_water_g = 0.0;
        let schedule = list
            .into_iter()
            .enumerate()
            .map(|(idx, row)| {
                let start_sec = elapsed_sec;
                let is_last = idx + 1 == total_len;
                let interval_sec = if is_last && row.interval_sec.trim().is_empty() {
                    target_total_sec
                        .and_then(|t| t.checked_sub(pre_last_sum))
                        .unwrap_or(0)
                } else {
                    row.interval_sec.trim().parse::<u32>().unwrap_or(0)
                };
                elapsed_sec = elapsed_sec.saturating_add(interval_sec);
                let water_g = row
                    .water_g
                    .trim()
                    .parse::<f64>()
                    .ok()
                    .filter(|v| v.is_finite() && *v > 0.0)
                    .unwrap_or(0.0);
                cumulative_water_g += water_g;
                let step_order = u8::try_from(idx + 1).unwrap_or(u8::MAX);
                let switch_state = if switch_on {
                    Some(row.switch_state)
                } else {
                    None
                };
                let switch_open_after_sec = if switch_on && row.switch_state == SwitchState::Closed
                {
                    row.switch_open_after_sec.trim().parse::<u32>().ok()
                } else {
                    None
                };
                let water_temp_c = row
                    .water_temp_c
                    .trim()
                    .parse::<f64>()
                    .ok()
                    .filter(|v| v.is_finite());
                let flow_rate_g_per_sec = row
                    .flow_rate_g_per_sec
                    .trim()
                    .parse::<f64>()
                    .ok()
                    .filter(|v| v.is_finite() && *v > 0.0);
                let pour_method = row.pour_method.trim().parse::<PourMethod>().ok();
                let pour_duration_sec = flow_rate_g_per_sec
                    .filter(|_| water_g > 0.0)
                    .map(|rate| ((water_g / rate).round() as u32).max(1));
                let wait_duration_sec = match (pour_duration_sec, interval_sec) {
                    (Some(p_s), iv) if iv > 0 => Some(iv.saturating_sub(p_s)),
                    _ => None,
                };
                PourSchedulePoint {
                    step_order,
                    start_sec,
                    interval_sec,
                    water_g,
                    cumulative_water_g,
                    agitate: row.agitate,
                    agitation_note: non_empty(row.agitation_note),
                    switch_state,
                    switch_open_after_sec,
                    water_temp_c,
                    flow_rate_g_per_sec,
                    pour_method,
                    pour_duration_sec,
                    wait_duration_sec,
                }
            })
            .collect::<Vec<_>>();

        let explicit_time_label = match time_mode.get() {
            TimeInputMode::Single => target_total_sec.map(format_duration_mmss),
            TimeInputMode::Range => {
                let lo = parse_mmss_opt(&time_min_min.get(), &time_min_sec.get())
                    .ok()
                    .flatten();
                let hi = parse_mmss_opt(&time_max_min.get(), &time_max_sec.get())
                    .ok()
                    .flatten();
                match (lo, hi) {
                    (Some(a), Some(b)) if a == b => Some(format_duration_mmss(a)),
                    (Some(a), Some(b)) => Some(format!(
                        "{}~{}",
                        format_duration_mmss(a),
                        format_duration_mmss(b)
                    )),
                    (Some(a), None) | (None, Some(a)) => Some(format_duration_mmss(a)),
                    (None, None) => None,
                }
            }
        };
        let total_time_label = explicit_time_label.or_else(|| {
            schedule
                .last()
                .filter(|p| p.interval_sec > 0 && elapsed_sec > 0)
                .map(|_| format_duration_mmss(elapsed_sec))
        });

        let y_min = ref_yield_min_g
            .get()
            .trim()
            .parse::<f64>()
            .ok()
            .filter(|&y| y.is_finite() && y > 0.0);
        let y_max = ref_yield_max_g
            .get()
            .trim()
            .parse::<f64>()
            .ok()
            .filter(|&y| y.is_finite() && y > 0.0);
        let yield_label = match (y_min, y_max) {
            (Some(a), Some(b)) if (a - b).abs() >= 1e-6 => {
                Some(format!("{}~{}g", format_input_num(a), format_input_num(b)))
            }
            (Some(y), _) | (None, Some(y)) => Some(format!("{}g", format_input_num(y))),
            (None, None) => None,
        };

        let style_val = brew_style.get();
        let ice_opt = if style_val == BrewStyle::Iced {
            ice_g
                .get()
                .trim()
                .parse::<f64>()
                .ok()
                .filter(|v| v.is_finite() && *v > 0.0)
        } else {
            None
        };

        (
            schedule,
            cumulative_water_g,
            style_val,
            ice_opt,
            total_time_label,
            yield_label,
        )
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

        let style_val = brew_style.get_untracked();
        let ice_val = if style_val == BrewStyle::Iced {
            match parse_opt_f64(&ice_g.get_untracked()) {
                Ok(Some(v)) if v <= 0.0 => {
                    on_notify.run(("얼음 양은 0보다 큰 숫자여야 합니다.".to_string(), true));
                    return;
                }
                Ok(v) => v,
                Err(_) => {
                    on_notify.run(("얼음 양은 숫자여야 합니다.".to_string(), true));
                    return;
                }
            }
        } else {
            None
        };

        let category_val = recipe_category.get_untracked();
        let additives_val =
            match additives.with_untracked(|rows| parse_additive_rows(category_val, rows)) {
                Ok(list) => list,
                Err(msg) => {
                    on_notify.run((msg, true));
                    return;
                }
            };

        let yield_min_opt = match parse_opt_f64(&ref_yield_min_g.get_untracked()) {
            Ok(Some(v)) if v <= 0.0 => {
                on_notify.run((
                    "기준 최종 추출량은 0보다 큰 숫자여야 합니다.".to_string(),
                    true,
                ));
                return;
            }
            Ok(v) => v,
            Err(_) => {
                on_notify.run((
                    "기준 최종 추출량은 0보다 큰 숫자여야 합니다.".to_string(),
                    true,
                ));
                return;
            }
        };
        let yield_max_opt = match parse_opt_f64(&ref_yield_max_g.get_untracked()) {
            Ok(Some(v)) if v <= 0.0 => {
                on_notify.run((
                    "기준 최종 추출량은 0보다 큰 숫자여야 합니다.".to_string(),
                    true,
                ));
                return;
            }
            Ok(v) => v,
            Err(_) => {
                on_notify.run((
                    "기준 최종 추출량은 0보다 큰 숫자여야 합니다.".to_string(),
                    true,
                ));
                return;
            }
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

        let (total_time_min_sec, total_time_max_sec) = match time_mode.get_untracked() {
            TimeInputMode::Single => {
                match parse_mmss_opt(
                    &time_single_min.get_untracked(),
                    &time_single_sec.get_untracked(),
                ) {
                    Ok(v) => (v, None),
                    Err(msg) => {
                        on_notify.run((msg.to_string(), true));
                        return;
                    }
                }
            }
            TimeInputMode::Range => {
                let min_s = match parse_mmss_opt(
                    &time_min_min.get_untracked(),
                    &time_min_sec.get_untracked(),
                ) {
                    Ok(v) => v,
                    Err(msg) => {
                        on_notify.run((msg.to_string(), true));
                        return;
                    }
                };
                let max_s = match parse_mmss_opt(
                    &time_max_min.get_untracked(),
                    &time_max_sec.get_untracked(),
                ) {
                    Ok(v) => v,
                    Err(msg) => {
                        on_notify.run((msg.to_string(), true));
                        return;
                    }
                };
                if let (Some(lo), Some(hi)) = (min_s, max_s)
                    && lo > hi
                {
                    on_notify.run((
                        "총 추출 시간의 최소값은 최대값보다 클 수 없습니다.".to_string(),
                        true,
                    ));
                    return;
                }
                (min_s, max_s)
            }
        };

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
        let rows = pours.get_untracked();
        let total_rows = rows.len();
        let mut steps = Vec::with_capacity(total_rows);
        let mut pre_last_sum = 0u32;
        for (idx, row) in rows.into_iter().enumerate() {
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
            let is_last = idx + 1 == total_rows;
            let interval_sec = if is_last {
                let trimmed = row.interval_sec.trim();
                if trimmed.is_empty() {
                    0
                } else {
                    match trimmed.parse::<u32>() {
                        Ok(v) => v,
                        Err(_) => {
                            on_notify.run((
                                format!(
                                    "{}차 완료 대기 시간은 0 이상의 정수(초)여야 합니다.",
                                    idx + 1
                                ),
                                true,
                            ));
                            return;
                        }
                    }
                }
            } else {
                match row.interval_sec.trim().parse::<u32>() {
                    Ok(v) => {
                        pre_last_sum = pre_last_sum.saturating_add(v);
                        v
                    }
                    Err(_) => {
                        on_notify.run((
                            format!(
                                "{}차 다음 차수 간격은 0 이상의 정수(초)여야 합니다.",
                                idx + 1
                            ),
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
            let flow_rate = match parse_opt_f64(&row.flow_rate_g_per_sec) {
                Ok(Some(v)) if v <= 0.0 => {
                    on_notify.run((
                        format!("{}차 권장 유속은 0보다 큰 숫자여야 합니다.", idx + 1),
                        true,
                    ));
                    return;
                }
                Ok(v) => v,
                Err(_) => {
                    on_notify.run((
                        format!("{}차 권장 유속은 숫자(g/s)여야 합니다.", idx + 1),
                        true,
                    ));
                    return;
                }
            };
            let pour_method = row.pour_method.trim().parse::<PourMethod>().ok();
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
                flow_rate_g_per_sec: flow_rate,
                pour_method,
            });
        }

        if let Some(target_total) = total_time_min_sec.or(total_time_max_sec)
            && total_rows > 1
            && target_total < pre_last_sum
        {
            on_notify.run((
                format!(
                    "총 추출 시간({})은 마지막 차수 시작 시간({})보다 크거나 같아야 합니다.",
                    format_duration_mmss(target_total),
                    format_duration_mmss(pre_last_sum)
                ),
                true,
            ));
            return;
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
        let description_opt = non_empty(description.get_untracked());
        let water_rec_opt = match water_rec_kind
            .get_untracked()
            .trim()
            .parse::<WaterRecommendationKind>()
        {
            Ok(kind) => non_empty(water_rec_value.get_untracked())
                .map(|value| WaterRecommendation { kind, value }),
            Err(_) => None,
        };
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
                        brew_style: style_val,
                        recipe_category: category_val,
                        additives: additives_val,
                        ice_g: ice_val,
                        is_switch_dripper: switch_enabled,
                        grind,
                        water_temp_min_c: t_min,
                        water_temp_max_c: t_max,
                        ref_coffee_g: coffee_val,
                        ref_yield_g: yield_min_opt,
                        ref_yield_max_g: yield_max_opt,
                        total_time_min_sec,
                        total_time_max_sec,
                        pours: steps,
                        description: description_opt,
                        water_recommendation: water_rec_opt,
                        memo: memo_opt,
                    })
                    .await
                    .map(|_| "레시피를 저장했습니다."),
                Some(id) => client
                    .update_recipe(
                        id,
                        &UpdateRecipeRequest {
                            name: name_val,
                            grinder: grinder_opt,
                            dripper: dripper_val,
                            filter: filter_opt,
                            brew_style: style_val,
                            recipe_category: category_val,
                            additives: additives_val,
                            ice_g: ice_val,
                            is_switch_dripper: switch_enabled,
                            grind,
                            water_temp_min_c: t_min,
                            water_temp_max_c: t_max,
                            ref_coffee_g: coffee_val,
                            ref_yield_g: yield_min_opt,
                            ref_yield_max_g: yield_max_opt,
                            total_time_min_sec,
                            total_time_max_sec,
                            pours: steps,
                            description: description_opt,
                            water_recommendation: water_rec_opt,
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

    let dripper_filter_options: Signal<Vec<String>> = Memo::new(move |_| {
        let mut names: Vec<String> = recipes.get().into_iter().map(|r| r.dripper).collect();
        names.extend(
            equipment
                .get()
                .into_iter()
                .filter(|e| e.kind == EquipmentKind::Dripper && !e.is_deleted)
                .map(|e| e.name),
        );
        // Keep a saved selection visible even if its dripper is gone or not loaded yet.
        names.push(filter_dripper.get());

        let mut names: Vec<String> = names
            .into_iter()
            .map(|n| n.trim().to_string())
            .filter(|n| !n.is_empty())
            .collect();
        names.sort_by_cached_key(|n| n.to_lowercase());
        names.dedup_by_key(|n| n.to_lowercase());
        names
    })
    .into();

    let has_active_filter = Memo::new(move |_| {
        !search_q.get().trim().is_empty()
            || filter_style.get().is_some()
            || !filter_dripper.get().trim().is_empty()
            || !filter_dripper_type.get().trim().is_empty()
            || !filter_category.get().trim().is_empty()
    });

    let filtered_recipes = Memo::new(move |_| {
        let q = search_q.get();
        let style_f = filter_style.get();
        let dripper_f = filter_dripper.get().trim().to_lowercase();
        let dtype = filter_dripper_type.get();
        let category_f = filter_category.get();
        let eq_list = equipment.get();
        let sort = sort_by.get();
        let order = custom_order.get();
        let mut list: Vec<Recipe> = recipes
            .get()
            .into_iter()
            .filter(|r| {
                style_f.is_none_or(|st| r.brew_style == st)
                    && (dripper_f.is_empty() || r.dripper.trim().to_lowercase() == dripper_f)
                    && matches_category_filter(r, &category_f)
                    && recipe_matches_dripper_type(r, &dtype, &eq_list)
                    && matches_recipe_query(r, &q)
            })
            .collect();
        sort_recipes(&mut list, sort, &order);
        list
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
                        </div>
                        <button type="button" class="btn btn-primary" on:click=open_create>
                            "+ 새 레시피"
                        </button>
                    </div>

                    <search>
                        <form class="filter-bar recipe-filter-bar" autocomplete="off" on:submit=move |ev| ev.prevent_default()>
                            <div class="recipe-filter-row">
                                <div class="field grow">
                                    <label for="recipe-search">"레시피 검색"</label>
                                    <input
                                        id="recipe-search"
                                        name="q"
                                        type="search"
                                        autocomplete="off"
                                        placeholder="레시피명, 초성(ㅋㄹㄹㅁㅌ), 드리퍼 등으로 검색..."
                                        prop:value=move || search_q.get()
                                        on:input=move |ev| search_q.set(event_target_value(&ev))
                                    />
                                </div>
                                <div class="field recipe-style-field">
                                    <label>"추출 방식"</label>
                                    <div class="time-mode-toggle" role="group" aria-label="레시피 추출 방식 필터">
                                        <button
                                            type="button"
                                            class=move || if filter_style.get().is_none() { "time-mode-btn active" } else { "time-mode-btn" }
                                            aria-pressed=move || if filter_style.get().is_none() { "true" } else { "false" }
                                            on:click=move |_| filter_style.set(None)
                                        >
                                            "전체"
                                        </button>
                                        <button
                                            type="button"
                                            class=move || if filter_style.get() == Some(BrewStyle::Hot) { "time-mode-btn active" } else { "time-mode-btn" }
                                            aria-pressed=move || if filter_style.get() == Some(BrewStyle::Hot) { "true" } else { "false" }
                                            on:click=move |_| filter_style.set(Some(BrewStyle::Hot))
                                        >
                                            "핫"
                                        </button>
                                        <button
                                            type="button"
                                            class=move || if filter_style.get() == Some(BrewStyle::Iced) { "time-mode-btn active" } else { "time-mode-btn" }
                                            aria-pressed=move || if filter_style.get() == Some(BrewStyle::Iced) { "true" } else { "false" }
                                            on:click=move |_| filter_style.set(Some(BrewStyle::Iced))
                                        >
                                            "아이스"
                                        </button>
                                    </div>
                                </div>
                                <div class="field recipe-style-field">
                                    <label>"레시피 분류"</label>
                                    <div class="time-mode-toggle" role="group" aria-label="레시피 분류 필터">
                                        {CATEGORY_FILTERS
                                            .into_iter()
                                            .map(|(value, label)| {
                                                let is_active = move || filter_category.with(|c| c == value);
                                                view! {
                                                    <button
                                                        type="button"
                                                        class=move || if is_active() { "time-mode-btn active" } else { "time-mode-btn" }
                                                        aria-pressed=move || if is_active() { "true" } else { "false" }
                                                        on:click=move |_| filter_category.set(value.to_string())
                                                    >
                                                        {label}
                                                    </button>
                                                }
                                            })
                                            .collect_view()}
                                    </div>
                                </div>
                            </div>
                            <div class="recipe-filter-row">
                                <div class="field">
                                    <label for="recipe-filter-dripper">"드리퍼"</label>
                                    <select
                                        id="recipe-filter-dripper"
                                        on:change=move |ev| filter_dripper.set(event_target_value(&ev))
                                    >
                                        <option value="" prop:selected=move || filter_dripper.get().trim().is_empty()>
                                            "전체 드리퍼"
                                        </option>
                                        {move || dripper_filter_options.get()
                                            .into_iter()
                                            .map(|name| {
                                                let key = name.to_lowercase();
                                                let value = name.clone();
                                                view! {
                                                    <option
                                                        value=value
                                                        prop:selected=move || filter_dripper.get().trim().to_lowercase() == key
                                                    >
                                                        {name}
                                                    </option>
                                                }
                                            })
                                            .collect_view()}
                                    </select>
                                </div>
                                <div class="field">
                                    <label for="recipe-filter-dripper-type">"드리퍼 종류"</label>
                                    <select
                                        id="recipe-filter-dripper-type"
                                        on:change=move |ev| filter_dripper_type.set(event_target_value(&ev))
                                    >
                                        {DRIPPER_TYPE_FILTERS
                                            .into_iter()
                                            .map(|(value, label)| view! {
                                                <option value=value prop:selected=move || filter_dripper_type.get() == value>
                                                    {label}
                                                </option>
                                            })
                                            .collect_view()}
                                    </select>
                                </div>
                                <div class="field recipe-sort-field">
                                    <label for="recipe-sort-by">"정렬 기준"</label>
                                    <select
                                        id="recipe-sort-by"
                                        prop:value=move || sort_by.get().as_str()
                                        on:change=move |ev| sort_by.set(RecipeSortBy::from_str_opt(&event_target_value(&ev)))
                                    >
                                        {RecipeSortBy::all()
                                            .into_iter()
                                            .map(|sb| view! {
                                                <option value=sb.as_str() prop:selected=move || sort_by.get() == sb>
                                                    {sb.label_ko()}
                                                </option>
                                            })
                                            .collect_view()}
                                    </select>
                                </div>
                                <Show when=move || has_active_filter.get()>
                                    <button
                                        type="button"
                                        class="btn recipe-filter-reset"
                                        on:click=move |_| {
                                            search_q.set(String::new());
                                            filter_style.set(None);
                                            filter_dripper.set(String::new());
                                            filter_dripper_type.set(String::new());
                                            filter_category.set(String::new());
                                        }
                                    >
                                        "초기화"
                                    </button>
                                </Show>
                            </div>
                        </form>
                    </search>

                    <Show when=move || sort_by.get() == RecipeSortBy::Custom>
                        <div class="custom-sort-banner">
                            "사용자 지정 정렬 중 · 각 카드의 ↑/↓ 버튼으로 순서를 변경할 수 있습니다."
                        </div>
                    </Show>

                    {move || {
                        let items = filtered_recipes.get();
                        let is_custom = sort_by.get() == RecipeSortBy::Custom;
                        let visible_ids: Vec<Uuid> = items.iter().map(|r| r.id).collect();
                        let total_visible = items.len();
                        if items.is_empty() {
                            view! {
                                <div class="empty-state">
                                    <p>
                                        {move || if has_active_filter.get() {
                                            "조건에 맞는 레시피가 없습니다."
                                        } else {
                                            "등록된 레시피가 없습니다."
                                        }}
                                    </p>
                                </div>
                            }
                            .into_any()
                        } else {
                            view! {
                                <div class="card-grid">
                                    {items
                                        .into_iter()
                                        .enumerate()
                                        .map(|(idx, recipe)| {
                                            let recipe_for_detail = recipe.clone();
                                            let recipe_for_edit = recipe.clone();
                                            let recipe_id = recipe.id;
                                            let vis_up = visible_ids.clone();
                                            let vis_down = visible_ids.clone();
                                            let is_first = idx == 0;
                                            let is_last = idx + 1 >= total_visible;
                                            let recipe_name_for_del = recipe.name.clone();
                                            let dripper_label = recipe.dripper.clone();
                                            let desc_opt = recipe.description.clone();
                                            let is_variation = recipe.is_variation();
                                            let additives_label = recipe.additives_summary();
                                            view! {
                                                <article class="card recipe-card-minimal stack">
                                                    <div class="row-between" style="align-items: flex-start; gap: 0.5rem;">
                                                        <h2 class="card-title">{recipe.name}</h2>
                                                        {is_custom.then(|| view! {
                                                            <span class="reorder-btn-group">
                                                                <button
                                                                    type="button"
                                                                    class="btn btn-sm reorder-btn"
                                                                    aria-label="위로 이동"
                                                                    disabled=is_first
                                                                    on:click=move |_| {
                                                                        let next = reorder_custom_ids(&vis_up, &custom_order.get_untracked(), recipe_id, true);
                                                                        custom_order.set(next);
                                                                    }
                                                                >
                                                                    "↑"
                                                                </button>
                                                                <button
                                                                    type="button"
                                                                    class="btn btn-sm reorder-btn"
                                                                    aria-label="아래로 이동"
                                                                    disabled=is_last
                                                                    on:click=move |_| {
                                                                        let next = reorder_custom_ids(&vis_down, &custom_order.get_untracked(), recipe_id, false);
                                                                        custom_order.set(next);
                                                                    }
                                                                >
                                                                    "↓"
                                                                </button>
                                                            </span>
                                                        })}
                                                    </div>
                                                    <p class="recipe-card-dripper">{dripper_label}</p>
                                                    {is_variation.then(|| view! {
                                                        <div class="recipe-card-variation">
                                                            <span class="metric-chip chip-variation">"바리에이션"</span>
                                                            {additives_label.map(|label| view! {
                                                                <span class="recipe-card-additives" title=label.clone()>{label.clone()}</span>
                                                            })}
                                                        </div>
                                                    })}
                                                    {desc_opt.map(|d| view! {
                                                        <p class="recipe-card-desc">{d}</p>
                                                    })}

                                                    <div class="row recipe-card-actions" style="margin-block-start: auto;">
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
                                                            on:click=move |_| open_detail(recipe_for_detail.clone())
                                                        >
                                                            "자세히 보기"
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
                                <SearchableSelect
                                    id="recipe-template-select"
                                    selected_id=template_id
                                    options=template_recipe_options
                                    placeholder="기존 레시피 검색·선택하여 불러오기..."
                                    allow_clear=true
                                    clear_label="선택 안 함"
                                    on_select=Callback::new(move |val: String| {
                                        if let Ok(tid) = Uuid::parse_str(val.trim())
                                            && let Some(found) = recipes.get_untracked().into_iter().find(|r| r.id == tid)
                                        {
                                            editing_id.set(None);
                                            fill_from_recipe(found);
                                            on_notify.run((
                                                "레시피 내용을 불러왔습니다. 수정할 부분만 변경해 등록하세요.".to_string(),
                                                false,
                                            ));
                                        }
                                    })
                                />
                            </div>
                        </div>
                    </Show>

                    <div class="form-grid-2">
                        <div class="field field-full">
                            <div class="row" style="flex-wrap: wrap; align-items: flex-end; gap: 1rem;">
                                <div class="field" style="flex: 0 0 auto;">
                                    <label>"추출 방식 *"</label>
                                    <div class="time-mode-toggle" role="group" aria-label="레시피 추출 방식">
                                        <button
                                            id="recipe-style-hot"
                                            type="button"
                                            class=move || if brew_style.get() == BrewStyle::Hot { "time-mode-btn active" } else { "time-mode-btn" }
                                            aria-pressed=move || if brew_style.get() == BrewStyle::Hot { "true" } else { "false" }
                                            on:click=move |_| brew_style.set(BrewStyle::Hot)
                                        >
                                            "핫"
                                        </button>
                                        <button
                                            id="recipe-style-iced"
                                            type="button"
                                            class=move || if brew_style.get() == BrewStyle::Iced { "time-mode-btn active" } else { "time-mode-btn" }
                                            aria-pressed=move || if brew_style.get() == BrewStyle::Iced { "true" } else { "false" }
                                            on:click=move |_| brew_style.set(BrewStyle::Iced)
                                        >
                                            "아이스"
                                        </button>
                                    </div>
                                </div>
                                <div class="field" style="flex: 0 0 auto;">
                                    <label>"레시피 분류 *"</label>
                                    <div class="time-mode-toggle" role="group" aria-label="레시피 분류">
                                        {RecipeCategory::all()
                                            .into_iter()
                                            .map(|category| {
                                                let is_active = move || recipe_category.get() == category;
                                                view! {
                                                    <button
                                                        id=format!("recipe-category-{category}")
                                                        type="button"
                                                        class=move || if is_active() { "time-mode-btn active" } else { "time-mode-btn" }
                                                        aria-pressed=move || if is_active() { "true" } else { "false" }
                                                        on:click=move |_| recipe_category.set(category)
                                                    >
                                                        {category_form_label(category)}
                                                    </button>
                                                }
                                            })
                                            .collect_view()}
                                    </div>
                                </div>
                                <Show when=move || brew_style.get() == BrewStyle::Iced>
                                    <div class="field" style="min-width: 180px; max-width: 240px;">
                                        <label for="recipe-ice-g">"얼음 양 (g, 선택)"</label>
                                        <input
                                            id="recipe-ice-g"
                                            type="number"
                                            autocomplete="off"
                                            step="0.1"
                                            min="0.1"
                                            placeholder="예: 100"
                                            prop:value=move || ice_g.get()
                                            on:input=move |ev| ice_g.set(event_target_value(&ev))
                                        />
                                    </div>
                                </Show>
                            </div>
                        </div>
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
                            <label for="recipe-description">"설명 (조회 화면 1줄 요약 · 선택)"</label>
                            <input
                                id="recipe-description"
                                type="text"
                                autocomplete="off"
                                placeholder="예: 단맛 강조 밸런스 데일리 레시피"
                                prop:value=move || description.get()
                                on:input=move |ev| description.set(event_target_value(&ev))
                            />
                        </div>
                    </div>

                    <Show when=move || {
                        recipe_category.get() == RecipeCategory::Filter && !additives.with(Vec::is_empty)
                    }>
                        <p class="hint" role="status" style="margin: 0;">
                            {move || format!(
                                "'일반 브루잉'으로 저장하면 바리에이션 재료 {}개가 제거됩니다. '바리에이션'으로 되돌리면 그대로 유지됩니다.",
                                additives.with(Vec::len)
                            )}
                        </p>
                    </Show>

                    <Show when=move || recipe_category.get() == RecipeCategory::Variation>
                        <div class="sub-panel stack" role="group" aria-labelledby="variation-panel-title" style="gap: 0.75rem;">
                            <div class="label-with-tip">
                                <strong id="variation-panel-title">"바리에이션 재료"</strong>
                                <InfoTip
                                    id="tip-recipe-variation"
                                    label="바리에이션 재료 설명"
                                    text="추출 전후에 더하는 우유, 시럽, 토닉워터 등을 적습니다. 기준 비율과 물량 계산에는 포함되지 않습니다. 프리셋을 누르면 현재 재료 목록이 바뀝니다."
                                />
                            </div>
                            <div class="variation-preset-row" role="group" aria-label="바리에이션 프리셋">
                                {VARIATION_PRESETS
                                    .iter()
                                    .map(|preset| view! {
                                        <button type="button" class="chip-btn" on:click=move |_| apply_preset(preset)>
                                            {preset.label}
                                        </button>
                                    })
                                    .collect_view()}
                            </div>
                            <datalist id="additive-name-suggestions">
                                {ADDITIVE_NAME_SUGGESTIONS
                                    .into_iter()
                                    .map(|name| view! { <option value=name></option> })
                                    .collect_view()}
                            </datalist>
                            <For
                                each=move || additives.get()
                                key=|row| row.key
                                children=move |row| {
                                    let key = row.key;
                                    let read = move |get: fn(&AdditiveRowDraft) -> String| {
                                        additives.with(|rows| {
                                            rows.iter().find(|r| r.key == key).map(get).unwrap_or_default()
                                        })
                                    };
                                    let edit = move |set: fn(&mut AdditiveRowDraft, String), value: String| {
                                        additives.update(|rows| {
                                            if let Some(row) = rows.iter_mut().find(|r| r.key == key) {
                                                set(row, value);
                                            }
                                        });
                                    };
                                    // A unit outside the list (e.g. created by AI) stays selectable.
                                    let custom_unit = (!ADDITIVE_UNITS.contains(&row.unit.as_str()))
                                        .then(|| row.unit.clone());
                                    let units = ADDITIVE_UNITS.into_iter().map(str::to_string).chain(custom_unit);
                                    view! {
                                        <fieldset class="additive-row-card">
                                            <legend class="visually-hidden">"바리에이션 재료 항목"</legend>
                                            <div class="field additive-name-field">
                                                <label for=format!("additive-name-{key}")>"재료 *"</label>
                                                <input
                                                    id=format!("additive-name-{key}")
                                                    type="text"
                                                    list="additive-name-suggestions"
                                                    autocomplete="off"
                                                    required
                                                    placeholder="예: 우유"
                                                    prop:value=move || read(|r| r.name.clone())
                                                    on:input=move |ev| edit(|r, v| r.name = v, event_target_value(&ev))
                                                />
                                            </div>
                                            <div class="field">
                                                <label for=format!("additive-amount-{key}")>"양 *"</label>
                                                <input
                                                    id=format!("additive-amount-{key}")
                                                    type="number"
                                                    autocomplete="off"
                                                    step="any"
                                                    min="0"
                                                    required
                                                    placeholder="예: 120"
                                                    prop:value=move || read(|r| r.amount.clone())
                                                    on:input=move |ev| edit(|r, v| r.amount = v, event_target_value(&ev))
                                                />
                                            </div>
                                            <div class="field">
                                                <label for=format!("additive-unit-{key}")>"단위"</label>
                                                <select
                                                    id=format!("additive-unit-{key}")
                                                    on:change=move |ev| edit(|r, v| r.unit = v, event_target_value(&ev))
                                                >
                                                    {units
                                                        .map(|unit| {
                                                            let value = unit.clone();
                                                            let label = unit.clone();
                                                            view! {
                                                                <option value=value prop:selected=move || read(|r| r.unit.clone()) == unit>
                                                                    {label}
                                                                </option>
                                                            }
                                                        })
                                                        .collect_view()}
                                                </select>
                                            </div>
                                            <div class="field additive-temp-field">
                                                <label for=format!("additive-temp-{key}")>"온도 (°C)"</label>
                                                <input
                                                    id=format!("additive-temp-{key}")
                                                    type="number"
                                                    autocomplete="off"
                                                    step="any"
                                                    min="0"
                                                    max="100"
                                                    placeholder="선택"
                                                    prop:value=move || read(|r| r.temp_c.clone())
                                                    on:input=move |ev| edit(|r, v| r.temp_c = v, event_target_value(&ev))
                                                />
                                            </div>
                                            <div class="field additive-timing-field">
                                                <label for=format!("additive-timing-{key}")>"넣는 시점"</label>
                                                <select
                                                    id=format!("additive-timing-{key}")
                                                    on:change=move |ev| edit(
                                                        |r, v| r.timing = v.parse().unwrap_or_default(),
                                                        event_target_value(&ev),
                                                    )
                                                >
                                                    {AdditiveTiming::all()
                                                        .into_iter()
                                                        .map(|timing| view! {
                                                            <option
                                                                value=timing.as_str()
                                                                prop:selected=move || read(|r| r.timing.to_string()) == timing.as_str()
                                                            >
                                                                {additive_timing_label(timing)}
                                                            </option>
                                                        })
                                                        .collect_view()}
                                                </select>
                                            </div>
                                            <div class="field additive-note-field">
                                                <label for=format!("additive-note-{key}")>"메모"</label>
                                                <input
                                                    id=format!("additive-note-{key}")
                                                    type="text"
                                                    autocomplete="off"
                                                    placeholder="선택 (예: 스팀)"
                                                    prop:value=move || read(|r| r.note.clone())
                                                    on:input=move |ev| edit(|r, v| r.note = v, event_target_value(&ev))
                                                />
                                            </div>
                                            <button
                                                type="button"
                                                class="btn btn-sm btn-danger additive-delete"
                                                aria-label=move || format!("{} 재료 삭제", read(|r| r.name.clone()))
                                                on:click=move |_| additives.update(|rows| rows.retain(|r| r.key != key))
                                            >
                                                "삭제"
                                            </button>
                                        </fieldset>
                                    }
                                }
                            />
                            <div>
                                <button id="btn-additive-add" type="button" class="btn btn-sm" on:click=add_additive>
                                    "+ 재료 추가"
                                </button>
                            </div>
                        </div>
                    </Show>

                    // 4 Collapsible Recipe Categories (Equipment & Water, Brew Parameters, Pour Steps, Memo)
                    <details class="bean-category-details" open>
                        <summary class="bean-category-summary">
                            <span class="bean-category-title">"기물 · 물 추천 (Equipment & Water)"</span>
                            <span class="category-summary-meta">
                                {move || {
                                    let d = dripper.get();
                                    let d = d.trim();
                                    if d.is_empty() { String::new() } else { d.to_string() }
                                }}
                            </span>
                        </summary>
                        <div class="bean-category-body stack">
                            <div class="form-grid-3">
                                <div class="field">
                                    <label for="recipe-dripper">"드리퍼 *"</label>
                                    <ComboBox
                                        id="recipe-dripper"
                                        value=dripper
                                        options=dripper_options
                                        placeholder="등록된 기물 검색·선택 또는 직접 입력"
                                        required=true
                                        on_select=on_dripper_select
                                    />
                                </div>
                                <Show when=move || user_prefs.get().recipe_fields.equip_grinder>
                                    <div class="field">
                                        <label for="recipe-grinder">"그라인더 (선택)"</label>
                                        <ComboBox
                                            id="recipe-grinder"
                                            value=grinder
                                            options=grinder_options
                                            placeholder="등록된 기물 검색·선택 또는 직접 입력 (선택)"
                                        />
                                    </div>
                                </Show>
                                <Show when=move || user_prefs.get().recipe_fields.equip_filter>
                                    <div class="field">
                                        <div class="label-with-tip">
                                            <label for="recipe-filter">"필터 (선택)"</label>
                                            {move || selected_dripper_shape.get().map(|shape| {
                                                let text = match shape {
                                                    DripperShape::Cone => "선택한 콘 드리퍼에 맞는 콘 필터만 표시합니다.",
                                                    DripperShape::FlatBottom => "선택한 플랫바텀 드리퍼에 맞는 플랫바텀 필터만 표시합니다.",
                                                    DripperShape::Hybrid => "선택한 하이브리드 드리퍼에 맞는 콘·플랫바텀 필터를 표시합니다.",
                                                };
                                                view! {
                                                    <InfoTip id="tip-recipe-filter-shape" label="필터 표시 기준 설명" text=text />
                                                }
                                            })}
                                        </div>
                                        <ComboBox
                                            id="recipe-filter"
                                            value=filter
                                            options=filter_options
                                            placeholder="등록된 기물 검색·선택 또는 직접 입력 (선택)"
                                        />
                                    </div>
                                </Show>
                            </div>

                            <Show when=move || user_prefs.get().recipe_fields.equip_switch_toggle>
                                <div class="label-with-tip">
                                <label class="checkbox-inline" for="recipe-switch-toggle">
                                    <input
                                        id="recipe-switch-toggle"
                                        type="checkbox"
                                        class="checkbox-custom"
                                        prop:checked=move || is_switch_dripper.get()
                                        on:change=move |ev| is_switch_dripper.set(event_target_checked(&ev))
                                    />
                                    <span>"스위치 드리퍼 사용"</span>
                                </label>
                                <InfoTip id="tip-recipe-switch" label="스위치 드리퍼 설명" text="차수마다 스위치 열림/닫힘을 정하고, 닫힘이면 몇 초 후 열지 설정할 수 있습니다." />
                                </div>
                            </Show>

                            <Show when=move || user_prefs.get().recipe_fields.equip_water_recommendation>
                                <div class="field">
                                    <div class="row-between" style="flex-wrap: wrap; gap: 0.45rem;">
                                        <label for="recipe-water-rec">"물 추천 (선택)"</label>
                                        <div class="time-mode-toggle" role="group" aria-label="물 추천 방식">
                                            <button
                                                type="button"
                                                class=move || if water_rec_kind.get().is_empty() { "time-mode-btn active" } else { "time-mode-btn" }
                                                on:click=move |_| {
                                                    water_rec_kind.set(String::new());
                                                    water_rec_value.set(String::new());
                                                }
                                            >
                                                "선택 안 함"
                                            </button>
                                            <button
                                                type="button"
                                                class=move || if water_rec_kind.get() == "ppm" { "time-mode-btn active" } else { "time-mode-btn" }
                                                on:click=move |_| water_rec_kind.set("ppm".to_string())
                                            >
                                                "PPM (경도)"
                                            </button>
                                            <button
                                                type="button"
                                                class=move || if water_rec_kind.get() == "blend" { "time-mode-btn active" } else { "time-mode-btn" }
                                                on:click=move |_| water_rec_kind.set("blend".to_string())
                                            >
                                                "생수 블렌드"
                                            </button>
                                        </div>
                                    </div>
                                    <Show when=move || !water_rec_kind.get().is_empty()>
                                        <input
                                            id="recipe-water-rec"
                                            type="text"
                                            autocomplete="off"
                                            placeholder=move || if water_rec_kind.get() == "ppm" {
                                                "예: 80 또는 60~80 (ppm 자동 표기)"
                                            } else {
                                                "예: 평창수 8 : 딥스 골드 2"
                                            }
                                            prop:value=move || water_rec_value.get()
                                            on:input=move |ev| water_rec_value.set(event_target_value(&ev))
                                        />
                                    </Show>
                                </div>
                            </Show>

                            <div class="category-field-editor-bar">
                                <button id="btn-recipe-fields-equip" type="button" class="btn btn-sm field-editor-inline-btn" on:click=move |_| open_field_editor(RecipeFieldCategory::Equipment)>
                                    "필드 편집"
                                </button>
                            </div>
                        </div>
                    </details>

                    <details class="bean-category-details" open>
                        <summary class="bean-category-summary">
                            <span class="bean-category-title">"기본 추출 조건 (Brew Parameters)"</span>
                            <span class="category-summary-meta">
                                {move || {
                                    let c = ref_coffee_g.get();
                                    let c = c.trim();
                                    if c.is_empty() { String::new() } else { format!("{c}g") }
                                }}
                            </span>
                        </summary>
                        <div class="bean-category-body stack">
                            <div class="form-grid-2">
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
                                <Show when=move || user_prefs.get().recipe_fields.param_ref_yield>
                                    <div class="field">
                                        <label for="recipe-yield-min">"기준 최종 추출량 (g, 선택)"</label>
                                        <div class="range-pair">
                                            <input
                                                id="recipe-yield-min"
                                                type="number"
                                                autocomplete="off"
                                                step="0.1"
                                                min="0.1"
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
                                                step="0.1"
                                                min="0.1"
                                                placeholder="최대"
                                                aria-label="기준 최종 추출량 최대 (g)"
                                                prop:value=move || ref_yield_max_g.get()
                                                on:input=move |ev| ref_yield_max_g.set(event_target_value(&ev))
                                            />
                                        </div>
                                    </div>
                                </Show>
                                <Show when=move || user_prefs.get().recipe_fields.param_total_time>
                                    <div class="field field-full">
                                    <div class="field-header-inline">
                                        <label for=move || {
                                            if time_mode.get() == TimeInputMode::Single {
                                                "recipe-time-single-min"
                                            } else {
                                                "recipe-time-min-min"
                                            }
                                        }>"총 추출 시간 (선택)"</label>
                                        <div class="time-mode-toggle" role="group" aria-label="총 추출 시간 입력 방식">
                                            <button
                                                type="button"
                                                class=move || {
                                                    if time_mode.get() == TimeInputMode::Single {
                                                        "time-mode-btn active"
                                                    } else {
                                                        "time-mode-btn"
                                                    }
                                                }
                                                aria-pressed=move || if time_mode.get() == TimeInputMode::Single { "true" } else { "false" }
                                                on:click=move |_| {
                                                    if time_mode.get_untracked() != TimeInputMode::Single {
                                                        total_time_auto_filled.set(false);
                                                        if time_single_min.get_untracked().trim().is_empty()
                                                            && time_single_sec.get_untracked().trim().is_empty()
                                                        {
                                                            let m = time_min_min.get_untracked();
                                                            let s = time_min_sec.get_untracked();
                                                            if !m.trim().is_empty() || !s.trim().is_empty() {
                                                                time_single_min.set(m);
                                                                time_single_sec.set(s);
                                                            } else {
                                                                time_single_min.set(time_max_min.get_untracked());
                                                                time_single_sec.set(time_max_sec.get_untracked());
                                                            }
                                                        }
                                                        time_mode.set(TimeInputMode::Single);
                                                    }
                                                }
                                            >
                                                "단일 (분:초)"
                                            </button>
                                            <button
                                                type="button"
                                                class=move || {
                                                    if time_mode.get() == TimeInputMode::Range {
                                                        "time-mode-btn active"
                                                    } else {
                                                        "time-mode-btn"
                                                    }
                                                }
                                                aria-pressed=move || if time_mode.get() == TimeInputMode::Range { "true" } else { "false" }
                                                on:click=move |_| {
                                                    if time_mode.get_untracked() != TimeInputMode::Range {
                                                        total_time_auto_filled.set(false);
                                                        if time_min_min.get_untracked().trim().is_empty()
                                                            && time_min_sec.get_untracked().trim().is_empty()
                                                        {
                                                            time_min_min.set(time_single_min.get_untracked());
                                                            time_min_sec.set(time_single_sec.get_untracked());
                                                        }
                                                        time_mode.set(TimeInputMode::Range);
                                                    }
                                                }
                                            >
                                                "범위 (최소 ~ 최대)"
                                            </button>
                                        </div>
                                    </div>
                                    <Show
                                        when=move || time_mode.get() == TimeInputMode::Range
                                        fallback=move || view! {
                                            <div class="time-pair time-single-box">
                                                <input
                                                    id="recipe-time-single-min"
                                                    type="number"
                                                    autocomplete="off"
                                                    step="1"
                                                    min="0"
                                                    placeholder="분"
                                                    aria-label="총 추출 시간 분"
                                                    prop:value=move || time_single_min.get()
                                                    on:input=move |ev| {
                                                        total_time_auto_filled.set(false);
                                                        time_single_min.set(event_target_value(&ev));
                                                    }
                                                />
                                                <span class="time-sep" aria-hidden="true">":"</span>
                                                <input
                                                    id="recipe-time-single-sec"
                                                    type="number"
                                                    autocomplete="off"
                                                    step="1"
                                                    min="0"
                                                    max="59"
                                                    placeholder="초"
                                                    aria-label="총 추출 시간 초"
                                                    prop:value=move || time_single_sec.get()
                                                    on:input=move |ev| {
                                                        total_time_auto_filled.set(false);
                                                        time_single_sec.set(event_target_value(&ev));
                                                    }
                                                />
                                            </div>
                                        }
                                    >
                                        <div class="time-range-pair">
                                            <div class="time-pair">
                                                <input
                                                    id="recipe-time-min-min"
                                                    type="number"
                                                    autocomplete="off"
                                                    step="1"
                                                    min="0"
                                                    placeholder="최소 분"
                                                    aria-label="총 추출 시간 최소 분"
                                                    prop:value=move || time_min_min.get()
                                                    on:input=move |ev| {
                                                        total_time_auto_filled.set(false);
                                                        time_min_min.set(event_target_value(&ev));
                                                    }
                                                />
                                                <span class="time-sep" aria-hidden="true">":"</span>
                                                <input
                                                    id="recipe-time-min-sec"
                                                    type="number"
                                                    autocomplete="off"
                                                    step="1"
                                                    min="0"
                                                    max="59"
                                                    placeholder="초"
                                                    aria-label="총 추출 시간 최소 초"
                                                    prop:value=move || time_min_sec.get()
                                                    on:input=move |ev| {
                                                        total_time_auto_filled.set(false);
                                                        time_min_sec.set(event_target_value(&ev));
                                                    }
                                                />
                                            </div>
                                            <span class="time-sep" aria-hidden="true">"~"</span>
                                            <div class="time-pair">
                                                <input
                                                    id="recipe-time-max-min"
                                                    type="number"
                                                    autocomplete="off"
                                                    step="1"
                                                    min="0"
                                                    placeholder="최대 분"
                                                    aria-label="총 추출 시간 최대 분"
                                                    prop:value=move || time_max_min.get()
                                                    on:input=move |ev| {
                                                        total_time_auto_filled.set(false);
                                                        time_max_min.set(event_target_value(&ev));
                                                    }
                                                />
                                                <span class="time-sep" aria-hidden="true">":"</span>
                                                <input
                                                    id="recipe-time-max-sec"
                                                    type="number"
                                                    autocomplete="off"
                                                    step="1"
                                                    min="0"
                                                    max="59"
                                                    placeholder="초"
                                                    aria-label="총 추출 시간 최대 초"
                                                    prop:value=move || time_max_sec.get()
                                                    on:input=move |ev| {
                                                        total_time_auto_filled.set(false);
                                                        time_max_sec.set(event_target_value(&ev));
                                                    }
                                                />
                                            </div>
                                        </div>
                                    </Show>
                                </div>
                                </Show>
                            </div>

                            <Show when=move || {
                                let rf = user_prefs.get().recipe_fields;
                                rf.param_grind_setting || rf.param_grind_micron || rf.param_water_temp
                            }>
                                <div class="sub-panel stack">
                                    <div class="label-with-tip">
                                        <strong>"분쇄도 및 물 온도 범위 (선택)"</strong>
                                        <Show when=move || user_prefs.get().recipe_fields.param_grind_setting>
                                            <InfoTip id="tip-recipe-grind" label="분쇄도 기준 설명" text="분쇄도는 사용 그라인더와 상관없이 EK43 또는 코만단테 C40 기준으로 작성해 주세요." />
                                        </Show>
                                    </div>
                                    <div class="form-grid-3">
                                        <Show when=move || user_prefs.get().recipe_fields.param_grind_setting>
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
                                        </Show>
                                        <Show when=move || user_prefs.get().recipe_fields.param_grind_micron>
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
                                        </Show>
                                        <Show when=move || user_prefs.get().recipe_fields.param_water_temp>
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
                                        </Show>
                                    </div>
                                </div>
                            </Show>

                            <div class="category-field-editor-bar">
                                <button id="btn-recipe-fields-param" type="button" class="btn btn-sm field-editor-inline-btn" on:click=move |_| open_field_editor(RecipeFieldCategory::Parameters)>
                                    "필드 편집"
                                </button>
                            </div>
                        </div>
                    </details>

                    <details class="bean-category-details" open>
                        <summary class="bean-category-summary">
                            <span class="bean-category-title">"차수별 추출 · 타임라인 (Pour Steps)"</span>
                            <span class="category-summary-meta">
                                {move || {
                                    let (total_water, _, _, _, count, _) = preview_summary.get();
                                    format!("{count}차 · {}g", format_input_num(total_water))
                                }}
                            </span>
                        </summary>
                        <div class="bean-category-body stack">
                        <div class="row-between">
                            <div class="label-with-tip">
                                <strong>"차수별 추출"</strong>
                                <InfoTip id="tip-recipe-pours" label="차수 간격·총 추출 시간 설명" text="차수마다 다음 차수까지의 시간(초)을 입력합니다. 마지막 차수(완료 대기)까지 채우면 총 추출 시간이, 총 추출 시간만 채우면 마지막 차수가 저장 시 자동 계산됩니다." />
                            </div>
                            <button type="button" class="btn btn-sm" on:click=add_pour>
                                "+ 차수 추가"
                            </button>
                        </div>

                        <For
                            each={move || pours.get().into_iter().enumerate().collect::<Vec<_>>()}
                            key={|(_, row)| row.key}
                            children={move |(idx, row)| {
                                let row_key = row.key;
                                let is_last = move || {
                                    pours.get().last().is_some_and(|r| r.key == row_key)
                                };
                                let interval_placeholder = move || {
                                    if !is_last() {
                                        return "예: 45".to_string();
                                    }
                                    let list = pours.get();
                                    let pre_last_sum = list
                                        .iter()
                                        .take(list.len().saturating_sub(1))
                                        .map(|r| r.interval_sec.trim().parse::<u32>().unwrap_or(0))
                                        .fold(0u32, u32::saturating_add);
                                    let target = match time_mode.get() {
                                        TimeInputMode::Single => {
                                            parse_mmss_opt(&time_single_min.get(), &time_single_sec.get())
                                                .ok()
                                                .flatten()
                                        }
                                        TimeInputMode::Range => {
                                            parse_mmss_opt(&time_min_min.get(), &time_min_sec.get())
                                                .ok()
                                                .flatten()
                                                .or_else(|| {
                                                    parse_mmss_opt(&time_max_min.get(), &time_max_sec.get())
                                                        .ok()
                                                        .flatten()
                                                })
                                        }
                                    };
                                    match target {
                                        Some(t) if t >= pre_last_sum => {
                                            format!("자동 ({}초)", t - pre_last_sum)
                                        }
                                        _ => "완료 대기 (비우면 자동)".to_string(),
                                    }
                                };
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
                                                    step="0.1"
                                                    min="0.1"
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
                                            <Show when=move || user_prefs.get().recipe_fields.pour_interval_sec>
                                                <div class="field">
                                                    <label for=format!("pour-i-{row_key}")>
                                                        {move || if is_last() { "완료 대기 (초)" } else { "다음 차수 간격 (초)" }}
                                                    </label>
                                                    <input
                                                        id=format!("pour-i-{row_key}")
                                                        type="number"
                                                        autocomplete="off"
                                                        step="1"
                                                        min="0"
                                                        placeholder=interval_placeholder
                                                        prop:value=move || {
                                                            pours.get().iter().find(|r| r.key == row_key).map(|r| r.interval_sec.clone()).unwrap_or_default()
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
                                            </Show>
                                            <Show when=move || user_prefs.get().recipe_fields.pour_water_temp>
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
                                            </Show>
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

                                        <Show when=move || {
                                            let rf = user_prefs.get().recipe_fields;
                                            rf.pour_flow_rate || rf.pour_method || rf.pour_agitate
                                        }>
                                            <div class="pour-extra-row">
                                                <Show when=move || user_prefs.get().recipe_fields.pour_flow_rate>
                                                    <div class="field pour-extra-field-flow">
                                                        <label for=format!("pour-fr-{row_key}")>"권장 유속 (g/s)"</label>
                                                        <input
                                                            id=format!("pour-fr-{row_key}")
                                                            type="number"
                                                            autocomplete="off"
                                                            step="0.1"
                                                            min="0.1"
                                                            placeholder="예: 5.0"
                                                            prop:value=move || {
                                                                pours.get().iter().find(|r| r.key == row_key).map(|r| r.flow_rate_g_per_sec.clone()).unwrap_or_default()
                                                            }
                                                            on:input=move |ev| {
                                                                let val = event_target_value(&ev);
                                                                pours.update(|list| {
                                                                    if let Some(item) = list.iter_mut().find(|r| r.key == row_key) {
                                                                        item.flow_rate_g_per_sec = val;
                                                                    }
                                                                });
                                                            }
                                                        />
                                                    </div>
                                                </Show>
                                                <Show when=move || user_prefs.get().recipe_fields.pour_method>
                                                    <div class="field pour-extra-field-method">
                                                        <label for=format!("pour-pm-{row_key}")>"푸어 방식"</label>
                                                        <select
                                                            id=format!("pour-pm-{row_key}")
                                                            prop:value=move || {
                                                                pours.get().iter().find(|r| r.key == row_key).map(|r| r.pour_method.clone()).unwrap_or_default()
                                                            }
                                                            on:change=move |ev| {
                                                                let val = event_target_value(&ev);
                                                                pours.update(|list| {
                                                                    if let Some(item) = list.iter_mut().find(|r| r.key == row_key) {
                                                                        item.pour_method = val;
                                                                    }
                                                                });
                                                            }
                                                        >
                                                            <option value="">"미지정"</option>
                                                            {PourMethod::all().into_iter().map(|m| view! {
                                                                <option value=m.as_str()>{m.label_ko()}</option>
                                                            }).collect_view()}
                                                        </select>
                                                    </div>
                                                </Show>
                                                <Show when=move || user_prefs.get().recipe_fields.pour_agitate>
                                                    <div class="field grow pour-agitate-field">
                                                        <label class="checkbox-inline checkbox-label-compact" for=format!("pour-ag-{row_key}")>
                                                            <input
                                                                id=format!("pour-ag-{row_key}")
                                                                type="checkbox"
                                                                class="checkbox-custom checkbox-custom-sm"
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
                                                                aria-label="교반 방법"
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
                                                </Show>
                                            </div>
                                        </Show>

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
                                let (total_water, ice_opt, total_liquid, ratio, count, yield_label) = preview_summary.get();
                                view! {
                                    <span class="metric-chip">{format!("총 {count}차")}</span>
                                    <span class="metric-chip">{format!("기준 총 물량: {total_water:.1}g")}</span>
                                    {ice_opt.map(|ice| view! {
                                        <span class="metric-chip chip-iced">{format!("얼음: {}g", format_input_num(ice))}</span>
                                        <span class="metric-chip">{format!("총 액체량(물+얼음): {total_liquid:.1}g")}</span>
                                    })}
                                    <span class="metric-chip positive">{format!("기준 비율: {ratio}")}</span>
                                    {yield_label.map(|yl| view! {
                                        <span class="metric-chip positive">{yl}</span>
                                    })}
                                }
                            }}
                            <Show when=move || recipe_category.get() == RecipeCategory::Variation>
                                <span class="metric-chip chip-variation">"바리에이션"</span>
                                {move || preview_additives
                                    .get()
                                    .into_iter()
                                    .map(|a| view! {
                                        <span class="metric-chip chip-variation">
                                            {format!("{}: {}", a.timing.label_ko(), a.formatted())}
                                        </span>
                                    })
                                    .collect_view()}
                            </Show>
                        </div>

                        <Show when=move || user_prefs.get().recipe_fields.pour_timeline_preview>
                            <div class="sub-panel stack" style="gap: 0.65rem;">
                                <strong>"추출 타임라인 미리보기"</strong>
                                {move || {
                                    let (schedule, total_water_g, style_val, ice_opt, total_time_label, yield_label) = preview_timeline.get();
                                    view! {
                                        <PourTimeline
                                            schedule=schedule
                                            is_switch=is_switch_dripper.get()
                                            brew_style=style_val
                                            additives=preview_additives.get()
                                            ice_g=ice_opt
                                            total_time_label=total_time_label
                                            yield_label=yield_label
                                            total_water_g=total_water_g
                                        />
                                    }
                                }}
                            </div>
                        </Show>
                        <div class="category-field-editor-bar">
                            <button id="btn-recipe-fields-pour" type="button" class="btn btn-sm field-editor-inline-btn" on:click=move |_| open_field_editor(RecipeFieldCategory::Pours)>
                                "필드 편집"
                            </button>
                        </div>
                        </div>
                    </details>

                    <details class="bean-category-details" open>
                        <summary class="bean-category-summary">
                            <span class="bean-category-title">"메모 (Memo)"</span>
                        </summary>
                        <div class="bean-category-body stack">
                            <div class="field">
                                <label for="recipe-memo">"자유 메모"</label>
                                <textarea
                                    id="recipe-memo"
                                    rows="4"
                                    placeholder="푸어 스타일, 주의사항 등..."
                                    prop:value=move || memo.get()
                                    on:input=move |ev| memo.set(event_target_value(&ev))
                                ></textarea>
                            </div>
                        </div>
                    </details>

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

            <dialog
                node_ref=detail_dialog_ref
                class="confirm-dialog recipe-detail-dialog"
                aria-labelledby="recipe-detail-title"
                on:click=move |ev| {
                    #[cfg(target_arch = "wasm32")]
                    {
                        use wasm_bindgen::JsCast;
                        if let Some(target) = ev.target()
                            && let Some(dlg) = detail_dialog_ref.get()
                        {
                            let dlg_el: &web_sys::Element = dlg.as_ref();
                            if target.dyn_ref::<web_sys::Element>() == Some(dlg_el) {
                                close_detail();
                            }
                        }
                    }
                    #[cfg(not(target_arch = "wasm32"))]
                    let _ = ev;
                }
                on:close=move |_| detail_recipe.set(None)
            >
                {move || detail_recipe.get().map(|r| {
                    let rf = user_prefs.get().recipe_fields;
                    let r_for_edit = r.clone();
                    let r_id = r.id;
                    let total_water = r.ref_total_water_g();
                    let style_val = r.brew_style;
                    let ice_opt = (style_val == BrewStyle::Iced)
                        .then_some(r.ice_g)
                        .flatten()
                        .filter(|&v| v > 0.0);
                    let ratio = r.ref_ratio_formatted();
                    let style_cls = if style_val == BrewStyle::Iced {
                        "metric-chip chip-iced"
                    } else {
                        "metric-chip chip-hot"
                    };
                    let yield_range = r.ref_yield_range_formatted();
                    let yield_ratio = r.ref_yield_ratio_formatted();
                    let yield_full = match (yield_range, yield_ratio) {
                        (Some(yr), Some(rt)) => Some(format!("{yr} ({rt})")),
                        (Some(yr), None) => Some(yr),
                        _ => None,
                    };
                    let total_time = r.total_time_formatted();
                    let grind_summary = {
                        let setting_part = if rf.param_grind_setting {
                            match (&r.grind.min_setting, &r.grind.max_setting) {
                                (Some(a), Some(b)) if a != b => Some(format!("{a}~{b}")),
                                (Some(a), _) | (_, Some(a)) => Some(a.clone()),
                                _ => None,
                            }
                        } else {
                            None
                        };
                        let micron_part = if rf.param_grind_micron {
                            match (r.grind.min_micron, r.grind.max_micron) {
                                (Some(a), Some(b)) if a != b => Some(format!("{a}~{b}µm")),
                                (Some(a), _) | (_, Some(a)) => Some(format!("{a}µm")),
                                _ => None,
                            }
                        } else {
                            None
                        };
                        match (setting_part, micron_part) {
                            (Some(s), Some(m)) => Some(format!("{s} ({m})")),
                            (Some(s), None) => Some(s),
                            (None, Some(m)) => Some(m),
                            (None, None) => None,
                        }
                    };
                    let step_temps: Vec<String> = r
                        .pours
                        .iter()
                        .filter_map(|p| p.water_temp_c)
                        .fold(Vec::<f64>::new(), |mut acc, t| {
                            if !acc.iter().any(|x| (*x - t).abs() < 1e-6) {
                                acc.push(t);
                            }
                            acc
                        })
                        .into_iter()
                        .map(format_input_num)
                        .collect();
                    let temp_summary = if step_temps.len() >= 2 {
                        Some(format!("{}°C", step_temps.join("/")))
                    } else {
                        r.temp_range_formatted().or_else(|| {
                            step_temps.first().map(|t| format!("{t}°C"))
                        })
                    };
                    let schedule = r.cumulative_water_schedule();
                    let is_sw = r.is_switch_dripper;
                    let is_variation = r.is_variation();
                    view! {
                        <div class="row-between" style="gap: 0.75rem; align-items: flex-start;">
                            <div class="row" style="gap: 0.5rem; align-items: center; flex-wrap: wrap;">
                                <h2 id="recipe-detail-title" class="card-title" style="margin: 0; font-size: 1.25rem;">
                                    {r.name.clone()}
                                </h2>
                                <span class=style_cls>{style_val.label_ko()}</span>
                                {is_variation.then(|| view! {
                                    <span class="metric-chip chip-variation">"바리에이션"</span>
                                })}
                                {is_sw.then(|| view! { <span class="metric-chip positive">"스위치"</span> })}
                            </div>
                            <button type="button" class="btn btn-sm" on:click=move |_| close_detail()>
                                "닫기"
                            </button>
                        </div>

                        <div class="recipe-detail-spec-card">
                            <div class="recipe-spec-kv">
                                <span>"드리퍼"</span>
                                <strong>{r.dripper.clone()}</strong>
                            </div>
                            {rf.equip_filter.then(|| view! {
                                <div class="recipe-spec-kv">
                                    <span>"필터"</span>
                                    <strong>{r.filter.clone().unwrap_or_else(|| "—".to_string())}</strong>
                                </div>
                            })}
                            {rf.equip_water_recommendation.then_some(r.water_recommendation.as_ref()).flatten().map(|wr| view! {
                                <div class="recipe-spec-kv">
                                    <span>"물"</span>
                                    <strong>{wr.formatted()}</strong>
                                </div>
                            })}
                            {ice_opt.map(|ice| view! {
                                <div class="recipe-spec-kv">
                                    <span>"얼음"</span>
                                    <strong>{format!("{}g", format_input_num(ice))}</strong>
                                </div>
                            })}
                            {is_variation.then(|| view! {
                                <div class="recipe-spec-kv">
                                    <span>"바리에이션 재료"</span>
                                    <strong>{r.additives_summary().unwrap_or_else(|| "—".to_string())}</strong>
                                </div>
                            })}

                            <hr class="recipe-spec-divider" />

                            <div class="recipe-hero-metrics">
                                <div class="recipe-hero-item">
                                    <span class="recipe-hero-label">"원두"</span>
                                    <span class="recipe-hero-value">{format!("{} g", format_input_num(r.ref_coffee_g))}</span>
                                </div>
                                <span class="recipe-hero-ratio">{ratio.clone()}</span>
                                <div class="recipe-hero-item">
                                    <span class="recipe-hero-label">"물"</span>
                                    <span class="recipe-hero-value value-water">{format!("{} g", format_input_num(total_water))}</span>
                                </div>
                                {rf.param_water_temp.then(|| view! {
                                    <div class="recipe-hero-item">
                                        <span class="recipe-hero-label">"온도"</span>
                                        <span class="recipe-hero-value value-temp">{temp_summary.clone().unwrap_or_else(|| "—".to_string())}</span>
                                    </div>
                                })}
                                {rf.param_total_time.then(|| view! {
                                    <div class="recipe-hero-item">
                                        <span class="recipe-hero-label">"시간"</span>
                                        <span class="recipe-hero-value">{total_time.clone().unwrap_or_else(|| "—".to_string())}</span>
                                    </div>
                                })}
                            </div>

                            {(rf.equip_grinder || rf.param_grind_setting || rf.param_grind_micron || (rf.param_ref_yield && yield_full.is_some())).then(|| view! {
                                <div class="recipe-sub-metrics">
                                    {rf.equip_grinder.then(|| view! {
                                        <div class="recipe-hero-item">
                                            <span class="recipe-hero-label">"그라인더"</span>
                                            <span class="recipe-sub-value">{r.grinder.clone().unwrap_or_else(|| "—".to_string())}</span>
                                        </div>
                                    })}
                                    {(rf.param_grind_setting || rf.param_grind_micron).then(|| view! {
                                        <div class="recipe-hero-item">
                                            <span class="recipe-hero-label">"분쇄도"</span>
                                            <span class="recipe-sub-value">{grind_summary.clone().unwrap_or_else(|| "—".to_string())}</span>
                                        </div>
                                    })}
                                    {rf.param_ref_yield.then_some(yield_full.clone()).flatten().map(|yf| view! {
                                        <div class="recipe-hero-item">
                                            <span class="recipe-hero-label">"목표 추출량"</span>
                                            <span class="recipe-sub-value">{yf}</span>
                                        </div>
                                    })}
                                </div>
                            })}
                        </div>

                        <div class="recipe-detail-cta-row">
                            <button
                                type="button"
                                class="btn recipe-detail-cta"
                                on:click=move |_| {
                                    close_detail();
                                    on_start_brew.run(r_id);
                                }
                            >
                                "타이머로 이 레시피 따라 내리기"
                            </button>
                        </div>

                        <div class="stack" style="gap: 0.45rem;">
                            <strong style="font-size: 0.95rem;">"추출 단계"</strong>
                            <RecipeDetailSteps
                                schedule=schedule
                                is_switch=is_sw
                                brew_style=style_val
                                additives=r.additives.clone()
                                ice_g=ice_opt
                                default_temp=r.water_temp_min_c
                            />
                        </div>

                        {r.memo.clone().map(|m| view! {
                            <div class="sub-panel stack" style="gap: 0.3rem;">
                                <strong style="font-size: 0.85rem; color: var(--text-muted);">"메모"</strong>
                                <p style="margin: 0; white-space: pre-wrap;">{m}</p>
                            </div>
                        })}

                        <div class="dialog-actions" style="flex-wrap: wrap;">
                            <button
                                type="button"
                                class="btn btn-primary btn-sm"
                                on:click=move |_| {
                                    close_detail();
                                    on_start_brew.run(r_id);
                                }
                            >
                                "브루잉 시작"
                            </button>
                            <button
                                type="button"
                                class="btn btn-sm"
                                on:click=move |_| {
                                    close_detail();
                                    open_edit(r_for_edit.clone());
                                }
                            >
                                "수정"
                            </button>
                            <button
                                type="button"
                                class="btn btn-sm"
                                on:click=move |_| close_detail()
                            >
                                "닫기"
                            </button>
                        </div>
                    }
                })}
            </dialog>

            <dialog
                node_ref=field_editor_dialog_ref
                class="confirm-dialog field-editor-dialog"
                aria-labelledby="recipe-field-editor-title"
                on:click=move |ev| {
                    #[cfg(target_arch = "wasm32")]
                    {
                        use wasm_bindgen::JsCast;
                        if let Some(target) = ev.target()
                            && let Some(dlg) = field_editor_dialog_ref.get()
                        {
                            let dlg_el: &web_sys::Element = dlg.as_ref();
                            if target.dyn_ref::<web_sys::Element>() == Some(dlg_el) {
                                close_field_editor();
                            }
                        }
                    }
                    #[cfg(not(target_arch = "wasm32"))]
                    let _ = ev;
                }
            >
                <div class="row-between">
                    <h1 id="recipe-field-editor-title">
                        {move || match active_field_category.get() {
                            Some(cat) => format!("{} — 필드 편집", cat.title_ko()),
                            None => "필드 편집".to_string(),
                        }}
                    </h1>
                    <button type="button" class="btn btn-sm" on:click=move |_| close_field_editor()>
                        "닫기"
                    </button>
                </div>
                <p class="hint" style="margin: 0;">"숨긴 항목의 기존 값은 그대로 보존됩니다."</p>

                <div class="stack" style="gap: 0.9rem;">
                    {move || match active_field_category.get() {
                        Some(RecipeFieldCategory::Equipment) => view! {
                            <section class="field-editor-section">
                                <div class="field-editor-grid">
                                    <label class="checkbox-inline"><input id="recipe-field-opt-grinder" type="checkbox" class="checkbox-custom" prop:checked=move || user_prefs.get().recipe_fields.equip_grinder on:change=move |ev| update_recipe_field_cfg(|c, v| c.equip_grinder = v, event_target_checked(&ev)) /><span>"그라인더"</span></label>
                                    <label class="checkbox-inline"><input type="checkbox" class="checkbox-custom" prop:checked=move || user_prefs.get().recipe_fields.equip_filter on:change=move |ev| update_recipe_field_cfg(|c, v| c.equip_filter = v, event_target_checked(&ev)) /><span>"필터"</span></label>
                                    <label class="checkbox-inline"><input type="checkbox" class="checkbox-custom" prop:checked=move || user_prefs.get().recipe_fields.equip_switch_toggle on:change=move |ev| update_recipe_field_cfg(|c, v| c.equip_switch_toggle = v, event_target_checked(&ev)) /><span>"스위치 드리퍼 설정"</span></label>
                                    <label class="checkbox-inline"><input type="checkbox" class="checkbox-custom" prop:checked=move || user_prefs.get().recipe_fields.equip_water_recommendation on:change=move |ev| update_recipe_field_cfg(|c, v| c.equip_water_recommendation = v, event_target_checked(&ev)) /><span>"물 추천"</span></label>
                                </div>
                                <p class="hint" style="margin: 0.5rem 0 0;">"드리퍼는 항상 표시"</p>
                            </section>
                        }.into_any(),
                        Some(RecipeFieldCategory::Parameters) => view! {
                            <section class="field-editor-section">
                                <div class="field-editor-grid">
                                    <label class="checkbox-inline"><input type="checkbox" class="checkbox-custom" prop:checked=move || user_prefs.get().recipe_fields.param_ref_yield on:change=move |ev| update_recipe_field_cfg(|c, v| c.param_ref_yield = v, event_target_checked(&ev)) /><span>"기준 최종 추출량"</span></label>
                                    <label class="checkbox-inline"><input type="checkbox" class="checkbox-custom" prop:checked=move || user_prefs.get().recipe_fields.param_total_time on:change=move |ev| update_recipe_field_cfg(|c, v| c.param_total_time = v, event_target_checked(&ev)) /><span>"총 추출 시간"</span></label>
                                    <label class="checkbox-inline"><input type="checkbox" class="checkbox-custom" prop:checked=move || user_prefs.get().recipe_fields.param_grind_setting on:change=move |ev| update_recipe_field_cfg(|c, v| c.param_grind_setting = v, event_target_checked(&ev)) /><span>"분쇄도 (EK43 / C40)"</span></label>
                                    <label class="checkbox-inline"><input type="checkbox" class="checkbox-custom" prop:checked=move || user_prefs.get().recipe_fields.param_grind_micron on:change=move |ev| update_recipe_field_cfg(|c, v| c.param_grind_micron = v, event_target_checked(&ev)) /><span>"마이크론 (µm)"</span></label>
                                    <label class="checkbox-inline"><input type="checkbox" class="checkbox-custom" prop:checked=move || user_prefs.get().recipe_fields.param_water_temp on:change=move |ev| update_recipe_field_cfg(|c, v| c.param_water_temp = v, event_target_checked(&ev)) /><span>"물 온도 (°C)"</span></label>
                                </div>
                                <p class="hint" style="margin: 0.5rem 0 0;">"기준 커피 양은 항상 표시"</p>
                            </section>
                        }.into_any(),
                        Some(RecipeFieldCategory::Pours) => view! {
                            <section class="field-editor-section">
                                <div class="field-editor-grid">
                                    <label class="checkbox-inline"><input type="checkbox" class="checkbox-custom" prop:checked=move || user_prefs.get().recipe_fields.pour_interval_sec on:change=move |ev| update_recipe_field_cfg(|c, v| c.pour_interval_sec = v, event_target_checked(&ev)) /><span>"다음 차수 간격 / 완료 대기"</span></label>
                                    <label class="checkbox-inline"><input type="checkbox" class="checkbox-custom" prop:checked=move || user_prefs.get().recipe_fields.pour_water_temp on:change=move |ev| update_recipe_field_cfg(|c, v| c.pour_water_temp = v, event_target_checked(&ev)) /><span>"구간 온도 (°C)"</span></label>
                                    <label class="checkbox-inline"><input type="checkbox" class="checkbox-custom" prop:checked=move || user_prefs.get().recipe_fields.pour_flow_rate on:change=move |ev| update_recipe_field_cfg(|c, v| c.pour_flow_rate = v, event_target_checked(&ev)) /><span>"권장 유속 (g/s)"</span></label>
                                    <label class="checkbox-inline"><input type="checkbox" class="checkbox-custom" prop:checked=move || user_prefs.get().recipe_fields.pour_method on:change=move |ev| update_recipe_field_cfg(|c, v| c.pour_method = v, event_target_checked(&ev)) /><span>"푸어 방식"</span></label>
                                    <label class="checkbox-inline"><input type="checkbox" class="checkbox-custom" prop:checked=move || user_prefs.get().recipe_fields.pour_agitate on:change=move |ev| update_recipe_field_cfg(|c, v| c.pour_agitate = v, event_target_checked(&ev)) /><span>"교반 진행"</span></label>
                                    <label class="checkbox-inline"><input type="checkbox" class="checkbox-custom" prop:checked=move || user_prefs.get().recipe_fields.pour_timeline_preview on:change=move |ev| update_recipe_field_cfg(|c, v| c.pour_timeline_preview = v, event_target_checked(&ev)) /><span>"추출 타임라인 미리보기"</span></label>
                                </div>
                                <p class="hint" style="margin: 0.5rem 0 0;">"차수별 물량은 항상 표시"</p>
                            </section>
                        }.into_any(),
                        None => view! { <div /> }.into_any(),
                    }}
                </div>

                <div class="dialog-actions">
                    <button
                        id="btn-recipe-field-reset"
                        type="button"
                        class="btn btn-sm"
                        on:click=move |_| reset_recipe_field_category()
                    >
                        "이 분류 기본값 복원"
                    </button>
                    <button
                        type="button"
                        class="btn btn-primary btn-sm"
                        on:click=move |_| close_field_editor()
                    >
                        "완료"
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
fn PourTimeline(
    schedule: Vec<PourSchedulePoint>,
    is_switch: bool,
    brew_style: BrewStyle,
    additives: Vec<RecipeAdditive>,
    ice_g: Option<f64>,
    total_time_label: Option<String>,
    yield_label: Option<String>,
    total_water_g: f64,
) -> impl IntoView {
    let before_brew = additive_labels(&additives, AdditiveTiming::BeforeBrew);
    let after_brew = additive_labels(&additives, AdditiveTiming::AfterBrew);
    let active_ice = (brew_style == BrewStyle::Iced)
        .then_some(ice_g)
        .flatten()
        .filter(|&v| v > 0.0);
    let finish_summary = match active_ice {
        Some(ice) => format!(
            "물 {}g + 얼음 {}g (총 {}g)",
            format_input_num(total_water_g),
            format_input_num(ice),
            format_input_num(total_water_g + ice)
        ),
        None => format!("총 물량 {}g", format_input_num(total_water_g)),
    };
    let is_wide_time = total_time_label.as_deref().is_some_and(|s| s.contains('~'));
    let timeline_cls = if is_wide_time {
        "pour-timeline pour-timeline-wide-time"
    } else {
        "pour-timeline"
    };
    let total_steps = schedule.len();
    view! {
        <ol class=timeline_cls aria-label="추출 타임라인">
            {active_ice.map(|ice| view! {
                <li class="pour-timeline-item pour-timeline-prep">
                    <span class="pour-timeline-time">"준비"</span>
                    <span class="pour-timeline-rail" aria-hidden="true">
                        <span class="pour-timeline-dot prep"></span>
                    </span>
                    <div class="pour-timeline-content">
                        <div class="pour-timeline-head">
                            <strong class="pour-timeline-title">"서버에 얼음 준비"</strong>
                            <span class="metric-chip chip-iced">{format!("얼음 {}g", format_input_num(ice))}</span>
                        </div>
                    </div>
                </li>
            })}
            {(!before_brew.is_empty()).then(|| timeline_additive_item("준비", "바리에이션 재료", before_brew))}
            {schedule
                .into_iter()
                .enumerate()
                .map(|(idx, pt)| {
                    let time_str = format_duration_mmss(pt.start_sec);
                    let title = if pt.step_order == 1 {
                        "1차 · 뜸들이기".to_string()
                    } else {
                        format!("{}차", pt.step_order)
                    };
                    let water_label = format!("+{}g", format_input_num(pt.water_g));
                    let cum_label = format!("누적 {}g", format_input_num(pt.cumulative_water_g));
                    let interval_note = if idx + 1 < total_steps {
                        Some(format!("다음 차수까지 {}초", pt.interval_sec))
                    } else if pt.interval_sec > 0 {
                        Some(format!("완료까지 {}초 대기", pt.interval_sec))
                    } else {
                        None
                    };
                    let ag_tag = pt.agitate.then(|| match pt.agitation_note.as_deref() {
                        Some(note) if !note.is_empty() => format!("교반: {note}"),
                        _ => "교반".to_string(),
                    });
                    let sw_tag = if is_switch {
                        pt.switch_state.map(|st| match (st, pt.switch_open_after_sec) {
                            (SwitchState::Closed, Some(sec)) => {
                                let open_at = format_duration_mmss(pt.start_sec.saturating_add(sec));
                                format!("스위치 닫힘 → {open_at} ({sec}초 후) 오픈")
                            }
                            (SwitchState::Closed, None) => "스위치 닫힘".to_string(),
                            (SwitchState::Open, _) => "스위치 열림".to_string(),
                        })
                    } else {
                        None
                    };
                    let temp_tag = pt
                        .water_temp_c
                        .map(|t| format!("온도 {}°C", format_input_num(t)));
                    let has_tags = ag_tag.is_some() || sw_tag.is_some() || temp_tag.is_some();
                    view! {
                        <li class="pour-timeline-item">
                            <span class="pour-timeline-time">{time_str}</span>
                            <span class="pour-timeline-rail" aria-hidden="true">
                                <span class="pour-timeline-dot"></span>
                            </span>
                            <div class="pour-timeline-content">
                                <div class="pour-timeline-head">
                                    <strong class="pour-timeline-title">{title}</strong>
                                    <span class="pour-timeline-water">{water_label}</span>
                                    <span class="pour-timeline-cum">{cum_label}</span>
                                    {interval_note.map(|n| view! {
                                        <span class="pour-timeline-interval">{n}</span>
                                    })}
                                </div>
                                {has_tags.then(|| view! {
                                    <div class="pour-timeline-tags">
                                        {ag_tag.map(|t| view! { <span class="metric-chip warn">{t}</span> })}
                                        {sw_tag.map(|t| view! { <span class="metric-chip positive">{t}</span> })}
                                        {temp_tag.map(|t| view! { <span class="metric-chip">{t}</span> })}
                                    </div>
                                })}
                            </div>
                        </li>
                    }
                })
                .collect_view()}

            <li class="pour-timeline-item pour-timeline-finish">
                <span class="pour-timeline-time">
                    {total_time_label.unwrap_or_else(|| "완료".to_string())}
                </span>
                <span class="pour-timeline-rail" aria-hidden="true">
                    <span class="pour-timeline-dot finish"></span>
                </span>
                <div class="pour-timeline-content">
                    <div class="pour-timeline-head">
                        <strong class="pour-timeline-title">"추출 완료 목표"</strong>
                        <span class="pour-timeline-cum">
                            {finish_summary}
                        </span>
                        {yield_label.map(|yl| view! {
                            <span class="metric-chip positive">{format!("목표 추출량 {yl}")}</span>
                        })}
                    </div>
                </div>
            </li>
            {(!after_brew.is_empty()).then(|| timeline_additive_item("완성", "바리에이션 추가", after_brew))}
        </ol>
    }
}

#[component]
fn RecipeDetailSteps(
    schedule: Vec<PourSchedulePoint>,
    is_switch: bool,
    brew_style: BrewStyle,
    additives: Vec<RecipeAdditive>,
    ice_g: Option<f64>,
    default_temp: Option<f64>,
) -> impl IntoView {
    let before_brew = additive_labels(&additives, AdditiveTiming::BeforeBrew);
    let after_brew = additive_labels(&additives, AdditiveTiming::AfterBrew);
    let active_ice = (brew_style == BrewStyle::Iced)
        .then_some(ice_g)
        .flatten()
        .filter(|&v| v > 0.0);
    let total = schedule.len();
    view! {
        <ol class="rstep-list" aria-label="추출 단계 상세">
            {active_ice.map(|ice| view! {
                <li class="rstep-row rstep-prep">
                    <div class="rstep-main">
                        <strong>"얼음 준비"</strong>
                        <span class="rstep-sub">"준비"</span>
                    </div>
                    <div class="rstep-meta">
                        <span class="metric-chip chip-iced">{format!("{} g", format_input_num(ice))}</span>
                    </div>
                </li>
            })}
            {(!before_brew.is_empty()).then(|| additive_step_row("준비 · 바리에이션 재료", before_brew))}
            {schedule.into_iter().enumerate().map(|(idx, pt)| {
                let is_last = idx + 1 == total;
                let prev_closed = is_switch && pt.switch_state == Some(SwitchState::Closed);
                let step_temp = pt.water_temp_c.or(default_temp);
                let wait_sec = pt.wait_duration_sec.unwrap_or(pt.interval_sec);
                let show_wait = (pt.pour_duration_sec.is_some() && wait_sec > 0) || (pt.pour_duration_sec.is_none() && (pt.interval_sec > 0 || !is_last));
                let wait_start = pt.start_sec.saturating_add(pt.pour_duration_sec.unwrap_or(0));
                let open_event = (prev_closed && pt.switch_open_after_sec.is_some())
                    .then(|| pt.start_sec.saturating_add(pt.switch_open_after_sec.unwrap_or(0)));
                view! {
                    {prev_closed.then(|| view! {
                        <li class="rstep-row rstep-valve">
                            <div class="rstep-main">
                                <strong>"밸브 닫기"</strong>
                                <span class="rstep-sub">"침지 준비"</span>
                            </div>
                            <span class="rstep-time">{format_duration_mmss(pt.start_sec)}</span>
                        </li>
                    })}
                    <li class="rstep-row rstep-pour">
                        <div class="rstep-main-col">
                            <div class="rstep-main">
                                <strong>{format!("푸어 · {}차", pt.step_order)}</strong>
                                {pt.pour_method.map(|m| view! {
                                    <span class="rstep-tag-blue">{m.label_ko()}</span>
                                })}
                                {prev_closed.then(|| view! {
                                    <span class="rstep-sub">"침지"</span>
                                })}
                            </div>
                            <div class="rstep-note-line">
                                <span class="rstep-cum">{format!("누적 {}g", format_input_num(pt.cumulative_water_g))}</span>
                                {pt.flow_rate_g_per_sec.map(|fr| view! {
                                    <span>{format!("· {} g/s", format_input_num(fr))}</span>
                                })}
                                {pt.agitate.then(|| view! {
                                    <span>{format!("· 교반{}", pt.agitation_note.as_deref().map(|n| format!("({n})")).unwrap_or_default())}</span>
                                })}
                            </div>
                        </div>
                        <div class="rstep-meta">
                            <span class="rstep-time">{format_duration_mmss(pt.start_sec)}</span>
                            <span class="rstep-water">{format!("{} g", format_input_num(pt.water_g))}</span>
                            {step_temp.map(|t| view! {
                                <span class="rstep-temp">{format!("{}°C", format_input_num(t))}</span>
                            })}
                            {pt.pour_duration_sec.map(|d| view! {
                                <span class="rstep-dur">{format!("{d} s")}</span>
                            })}
                        </div>
                    </li>
                    {show_wait.then(|| view! {
                        <li class="rstep-row rstep-wait">
                            <div class="rstep-main">
                                <strong>{if prev_closed { "침지 · 대기" } else { "대기" }}</strong>
                                <span class="rstep-sub">{if prev_closed { "밸브 닫힌 상태" } else if is_last { "마무리 추출" } else { "다음 차수 대기" }}</span>
                            </div>
                            <div class="rstep-meta">
                                <span class="rstep-time">{format_duration_mmss(wait_start)}</span>
                                <span class="rstep-dur">{format!("{wait_sec} s")}</span>
                            </div>
                        </li>
                    })}
                    {open_event.map(|open_at| view! {
                        <li class="rstep-row rstep-valve">
                            <div class="rstep-main">
                                <strong>"밸브 열기"</strong>
                                <span class="rstep-sub">{if is_last { "마무리 추출" } else { "투과" }}</span>
                            </div>
                            <span class="rstep-time">{format_duration_mmss(open_at)}</span>
                        </li>
                    })}
                }
            }).collect_view()}
            {(!after_brew.is_empty()).then(|| additive_step_row("완성 · 바리에이션 추가", after_brew))}
        </ol>
    }
}

fn additive_labels(additives: &[RecipeAdditive], timing: AdditiveTiming) -> Vec<String> {
    additives
        .iter()
        .filter(|a| a.timing == timing)
        .map(RecipeAdditive::formatted)
        .collect()
}

fn additive_chips(labels: Vec<String>) -> impl IntoView {
    labels
        .into_iter()
        .map(|label| view! { <span class="metric-chip chip-variation">{label}</span> })
        .collect_view()
}

/// Preparation or completion entry of [`PourTimeline`].
fn timeline_additive_item(
    time: &'static str,
    title: &'static str,
    labels: Vec<String>,
) -> impl IntoView {
    view! {
        <li class="pour-timeline-item pour-timeline-variation">
            <span class="pour-timeline-time">{time}</span>
            <span class="pour-timeline-rail" aria-hidden="true">
                <span class="pour-timeline-dot variation"></span>
            </span>
            <div class="pour-timeline-content">
                <div class="pour-timeline-head">
                    <strong class="pour-timeline-title">{title}</strong>
                    {additive_chips(labels)}
                </div>
            </div>
        </li>
    }
}

/// Preparation or completion entry of [`RecipeDetailSteps`].
fn additive_step_row(title: &'static str, labels: Vec<String>) -> impl IntoView {
    view! {
        <li class="rstep-row rstep-variation">
            <div class="rstep-main">
                <strong>{title}</strong>
            </div>
            <div class="rstep-meta">{additive_chips(labels)}</div>
        </li>
    }
}

fn default_pour_drafts() -> Vec<PourRowDraft> {
    let mk = |key, water_g: &str, interval_sec: &str| PourRowDraft {
        key,
        water_g: water_g.to_string(),
        interval_sec: interval_sec.to_string(),
        flow_rate_g_per_sec: String::new(),
        pour_method: String::new(),
        agitate: false,
        agitation_note: String::new(),
        switch_state: SwitchState::Open,
        switch_open_after_sec: String::new(),
        water_temp_c: String::new(),
    };
    vec![
        mk(1, "45", "45"),
        mk(2, "60", "45"),
        mk(3, "60", "45"),
        mk(4, "75", ""),
    ]
}

fn format_input_num(value: f64) -> String {
    if (value - value.round()).abs() < 1e-6 {
        format!("{:.0}", value.round())
    } else {
        format!("{value:.1}")
    }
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

fn split_mmss(total_sec: u32) -> (String, String) {
    let mins = total_sec / 60;
    let secs = total_sec % 60;
    (mins.to_string(), format!("{secs:02}"))
}

fn parse_mmss_opt(min_raw: &str, sec_raw: &str) -> Result<Option<u32>, &'static str> {
    let m_trim = min_raw.trim();
    let s_trim = sec_raw.trim();
    if m_trim.is_empty() && s_trim.is_empty() {
        return Ok(None);
    }
    let mins = if m_trim.is_empty() {
        0u32
    } else {
        m_trim
            .parse::<u32>()
            .map_err(|_| "총 추출 시간(분)은 0 이상의 정수여야 합니다.")?
    };
    let secs = if s_trim.is_empty() {
        0u32
    } else {
        s_trim
            .parse::<u32>()
            .map_err(|_| "총 추출 시간(초)은 0~59 사이의 정수여야 합니다.")?
    };
    if secs >= 60 {
        return Err("총 추출 시간(초)은 0~59 사이여야 합니다.");
    }
    let total = mins
        .checked_mul(60)
        .and_then(|v| v.checked_add(secs))
        .ok_or("총 추출 시간이 허용 범위를 초과했습니다.")?;
    if total == 0 {
        return Err("총 추출 시간은 1초 이상이어야 합니다.");
    }
    Ok(Some(total))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn row(name: &str, amount: &str) -> AdditiveRowDraft {
        AdditiveRowDraft {
            name: name.to_string(),
            amount: amount.to_string(),
            ..AdditiveRowDraft::blank(1)
        }
    }

    #[test]
    fn additive_rows_round_trip_without_rounding() {
        let additive = RecipeAdditive {
            name: "바닐라 시럽".to_string(),
            amount: 12.25,
            unit: "oz".to_string(),
            temp_c: Some(4.55),
            timing: AdditiveTiming::BeforeBrew,
            note: Some("잘 저어서".to_string()),
        };
        let row = AdditiveRowDraft::from_additive(1, additive.clone());
        assert_eq!(row.parse(1), Ok(additive));
    }

    #[test]
    fn additive_rows_reject_invalid_input() {
        for (name, amount, temp) in [
            (" ", "10", ""),
            ("우유", "", ""),
            ("우유", "0", ""),
            ("우유", "-1", ""),
            ("우유", "abc", ""),
            ("우유", "10", "101"),
            ("우유", "10", "hot"),
        ] {
            let row = AdditiveRowDraft {
                temp_c: temp.to_string(),
                ..row(name, amount)
            };
            assert!(row.parse(1).is_err(), "{name:?} {amount:?} {temp:?}");
        }
    }

    #[test]
    fn filter_recipes_drop_leftover_additive_drafts() {
        let rows = [row("우유", "120"), row("", "")];
        assert_eq!(
            parse_additive_rows(RecipeCategory::Filter, &rows),
            Ok(Vec::new())
        );
        assert!(parse_additive_rows(RecipeCategory::Variation, &rows).is_err());
        assert!(
            parse_additive_rows(RecipeCategory::Variation, &rows[..1])
                .is_ok_and(|list| list.len() == 1)
        );
    }

    #[test]
    fn presets_are_valid_additives() {
        for preset in &VARIATION_PRESETS {
            let additive = preset.additive();
            assert!(additive.validate().is_ok(), "{}", preset.label);
            assert!(ADDITIVE_UNITS.contains(&additive.unit.as_str()));
            assert!(ADDITIVE_NAME_SUGGESTIONS.contains(&additive.name.as_str()));
        }
        assert_eq!(
            VARIATION_PRESETS[0].additive().formatted(),
            "우유 120ml (60°C · 스팀 또는 따뜻하게)"
        );
    }
}
