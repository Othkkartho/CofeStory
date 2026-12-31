use chrono::{DateTime, Utc};
use cofestory_core::{
    Bean, CoeScores, CreateCuppingNoteRequest, CuppingNote, CuppingScores, EquipmentItem,
    EquipmentKind, NoteSortBy, Recipe, RoastLevel, ScoreSystem, UpdateCuppingNoteRequest,
    calculate_extraction_yield, format_duration_mmss, format_extraction_yield,
    format_signed_diff_g,
};
use leptos::prelude::*;
use uuid::Uuid;

use crate::api::ApiClient;
use crate::components::combobox::{ComboBox, ComboOption, SearchableSelect, SelectOption};
use crate::components::confirm_dialog::ConfirmDialog;
use crate::components::date_input::DateInput;
use crate::components::decimal_input::{DecimalInput, has_valid_decimal_places};
use crate::components::inventory::{format_roast_elapsed, today_local_date};
use crate::components::radar_chart::RadarChart;

/// Optional pre-fill payload forwarded from the brew timer.
#[derive(Debug, Clone)]
pub struct BrewDraftPrefill {
    pub recipe_id: Uuid,
    pub total_time_sec: u32,
}

#[derive(Debug, Clone)]
struct LegacyBeanFallback {
    id: Option<Uuid>,
    name: String,
    roastery: Option<String>,
    roast_date: Option<String>,
    roast_level: RoastLevel,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum NoteSearchField {
    All,
    Bean,
    Roastery,
    Tasting,
}

impl NoteSearchField {
    fn from_str_opt(s: &str) -> Self {
        match s {
            "bean" => Self::Bean,
            "roastery" => Self::Roastery,
            "tasting" => Self::Tasting,
            _ => Self::All,
        }
    }
}

#[component]
pub fn CuppingNotesView(
    api: RwSignal<ApiClient>,
    recipes: RwSignal<Vec<Recipe>>,
    notes: RwSignal<Vec<CuppingNote>>,
    equipment: RwSignal<Vec<EquipmentItem>>,
    beans: RwSignal<Vec<Bean>>,
    prefill: RwSignal<Option<BrewDraftPrefill>>,
    default_score_system: RwSignal<ScoreSystem>,
    on_reload: Callback<()>,
    on_notify: Callback<(String, bool)>,
    on_clear_notify: Callback<()>,
) -> impl IntoView {
    // 2-tier search & filter state
    let search_field = RwSignal::new(NoteSearchField::All);
    let search_q = RwSignal::new(String::new());
    let filter_recipe_id = RwSignal::new(String::new());
    let filter_roast = RwSignal::new(String::new());
    let sort_by = RwSignal::new(NoteSortBy::ConsumedDateDesc);
    let consumed_from = RwSignal::new(String::new());
    let consumed_to = RwSignal::new(String::new());
    let created_from = RwSignal::new(String::new());
    let created_to = RwSignal::new(String::new());

    let show_form = RwSignal::new(false);
    let saving = RwSignal::new(false);
    let editing_id = RwSignal::new(Option::<Uuid>::None);
    let editing_brewed_at = RwSignal::new(Option::<DateTime<Utc>>::None);

    let recipe_id = RwSignal::new(String::new());
    let bean_id = RwSignal::new(String::new());
    // Preserves bean metadata when editing an older note whose bean was exhausted/deleted.
    let legacy_bean = RwSignal::new(Option::<LegacyBeanFallback>::None);

    let custom_consumed_date = RwSignal::new(false);
    let consumed_date_str = RwSignal::new(today_local_date().format("%Y-%m-%d").to_string());

    let grinder = RwSignal::new(String::new());
    let filter = RwSignal::new(String::new());
    let grinder_setting = RwSignal::new(String::new());
    let micron = RwSignal::new(String::new());
    let water_temp_c = RwSignal::new("93".to_string());
    let time_min = RwSignal::new(String::new());
    let time_sec = RwSignal::new(String::new());
    let coffee_g = RwSignal::new("16".to_string());
    let water_g = RwSignal::new("240".to_string());
    let yield_g = RwSignal::new(String::new());
    let tds_percent_str = RwSignal::new(String::new());

    let score_system = RwSignal::new(default_score_system.get_untracked());
    let overall_score_str = RwSignal::new("85".to_string());
    let aroma_str = RwSignal::new("3".to_string());
    let acidity_str = RwSignal::new("3".to_string());
    let sweetness_str = RwSignal::new("3".to_string());
    let bitterness_str = RwSignal::new("3".to_string());
    let body_str = RwSignal::new("3".to_string());

    let coe_clean_cup_str = RwSignal::new("6".to_string());
    let coe_sweetness_str = RwSignal::new("6".to_string());
    let coe_acidity_str = RwSignal::new("6".to_string());
    let coe_mouthfeel_str = RwSignal::new("6".to_string());
    let coe_flavor_str = RwSignal::new("6".to_string());
    let coe_aftertaste_str = RwSignal::new("6".to_string());
    let coe_balance_str = RwSignal::new("6".to_string());
    let coe_overall_str = RwSignal::new("6".to_string());

    let tasting_notes = RwSignal::new(String::new());
    let cupping_memo = RwSignal::new(String::new());

    let detail_note = RwSignal::new(Option::<CuppingNote>::None);
    let detail_dialog_ref = NodeRef::<leptos::html::Dialog>::new();

    let (confirm_open, set_confirm_open) = signal(false);
    let (confirm_title, set_confirm_title) = signal(String::new());
    let (confirm_message, set_confirm_message) = signal(String::new());
    let delete_target = RwSignal::new(Option::<Uuid>::None);

    let has_active_filters = Memo::new(move |_| {
        !search_q.get().trim().is_empty()
            || !filter_recipe_id.get().is_empty()
            || !filter_roast.get().is_empty()
            || !consumed_from.get().is_empty()
            || !consumed_to.get().is_empty()
            || !created_from.get().is_empty()
            || !created_to.get().is_empty()
            || sort_by.get() != NoteSortBy::ConsumedDateDesc
            || search_field.get() != NoteSearchField::All
    });

    let reset_filters = move |_| {
        search_field.set(NoteSearchField::All);
        search_q.set(String::new());
        filter_recipe_id.set(String::new());
        filter_roast.set(String::new());
        sort_by.set(NoteSortBy::ConsumedDateDesc);
        consumed_from.set(String::new());
        consumed_to.set(String::new());
        created_from.set(String::new());
        created_to.set(String::new());
    };

    let filtered_notes = Memo::new(move |_| {
        let q = search_q.get().trim().to_lowercase();
        let field = search_field.get();
        let rid_opt = Uuid::parse_str(filter_recipe_id.get().trim()).ok();
        let roast_opt = filter_roast.get().trim().parse::<RoastLevel>().ok();
        let c_from = consumed_from.get();
        let c_to = consumed_to.get();
        let r_from = created_from.get();
        let r_to = created_to.get();
        let sort = sort_by.get();

        let mut list: Vec<CuppingNote> = notes
            .get()
            .into_iter()
            .filter(|n| {
                if let Some(rid) = rid_opt
                    && n.recipe_id != rid
                {
                    return false;
                }
                if let Some(rl) = roast_opt
                    && n.roast_level != rl
                {
                    return false;
                }
                let consumed = n.effective_consumed_date();
                if !c_from.is_empty() && consumed.as_str() < c_from.as_str() {
                    return false;
                }
                if !c_to.is_empty() && consumed.as_str() > c_to.as_str() {
                    return false;
                }
                let created_date = n.created_at.format("%Y-%m-%d").to_string();
                if !r_from.is_empty() && created_date.as_str() < r_from.as_str() {
                    return false;
                }
                if !r_to.is_empty() && created_date.as_str() > r_to.as_str() {
                    return false;
                }
                if !q.is_empty() {
                    let matched = match field {
                        NoteSearchField::Bean => n.bean_name.to_lowercase().contains(&q),
                        NoteSearchField::Roastery => n
                            .roastery
                            .as_deref()
                            .unwrap_or("")
                            .to_lowercase()
                            .contains(&q),
                        NoteSearchField::Tasting => n
                            .tasting_notes
                            .as_deref()
                            .unwrap_or("")
                            .to_lowercase()
                            .contains(&q),
                        NoteSearchField::All => {
                            let hay = [
                                n.bean_name.as_str(),
                                n.roastery.as_deref().unwrap_or(""),
                                n.actual_grinder.as_deref().unwrap_or(""),
                                n.actual_filter.as_deref().unwrap_or(""),
                                n.grinder_setting.as_str(),
                                n.tasting_notes.as_deref().unwrap_or(""),
                                n.cupping_memo.as_deref().unwrap_or(""),
                            ]
                            .join(" ")
                            .to_lowercase();
                            hay.contains(&q)
                        }
                    };
                    if !matched {
                        return false;
                    }
                }
                true
            })
            .collect();

        list.sort_by(|a, b| match sort {
            NoteSortBy::ConsumedDateDesc => b
                .effective_consumed_date()
                .cmp(&a.effective_consumed_date())
                .then_with(|| b.created_at.cmp(&a.created_at)),
            NoteSortBy::ConsumedDateAsc => a
                .effective_consumed_date()
                .cmp(&b.effective_consumed_date())
                .then_with(|| a.created_at.cmp(&b.created_at)),
            NoteSortBy::CreatedAtDesc => b.created_at.cmp(&a.created_at),
            NoteSortBy::CreatedAtAsc => a.created_at.cmp(&b.created_at),
            NoteSortBy::OverallScoreDesc => b
                .scores
                .overall_score
                .total_cmp(&a.scores.overall_score)
                .then_with(|| b.created_at.cmp(&a.created_at)),
            NoteSortBy::OverallScoreAsc => a
                .scores
                .overall_score
                .total_cmp(&b.scores.overall_score)
                .then_with(|| a.created_at.cmp(&b.created_at)),
            NoteSortBy::BeanNameAsc => a
                .bean_name
                .to_lowercase()
                .cmp(&b.bean_name.to_lowercase())
                .then_with(|| b.created_at.cmp(&a.created_at)),
        });
        list
    });

    let active_beans = Memo::new(move |_| {
        beans
            .get()
            .into_iter()
            .filter(|b| !b.is_archived)
            .collect::<Vec<_>>()
    });

    let filter_recipe_options = Signal::derive(move || {
        recipes
            .get()
            .into_iter()
            .map(|r| SelectOption {
                id: r.id.to_string(),
                label: r.name,
                badge: Some(r.dripper),
            })
            .collect::<Vec<_>>()
    });

    let editor_recipe_options = Signal::derive(move || {
        recipes
            .get()
            .into_iter()
            .map(|r| SelectOption {
                id: r.id.to_string(),
                label: format!("{} ({})", r.name, r.ref_ratio_formatted()),
                badge: Some(r.dripper),
            })
            .collect::<Vec<_>>()
    });

    let editor_bean_options = Signal::derive(move || {
        let mut opts = Vec::new();
        if let Some(lb) = legacy_bean.get() {
            opts.push(SelectOption {
                id: "__legacy__".to_string(),
                label: format!("{} (기존 기록)", lb.name),
                badge: lb.roastery,
            });
        }
        for b in active_beans.get() {
            opts.push(SelectOption {
                id: b.id.to_string(),
                label: b.name,
                badge: b.roastery,
            });
        }
        opts
    });

    let selected_recipe = Memo::new(move |_| {
        let rid = Uuid::parse_str(recipe_id.get().trim()).ok()?;
        recipes.get().into_iter().find(|r| r.id == rid)
    });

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

    let filter_options = Signal::derive(move || {
        let d_shape = selected_recipe.get().and_then(|r| {
            equipment
                .get()
                .into_iter()
                .find(|e| {
                    e.kind == EquipmentKind::Dripper
                        && e.name.trim().eq_ignore_ascii_case(r.dripper.trim())
                })
                .and_then(|d| d.dripper_shape)
        });
        equipment
            .get()
            .into_iter()
            .filter(|e| e.kind == EquipmentKind::Filter)
            .filter(|f| match d_shape {
                Some(shape) => shape.accepts_filter(f.filter_shape),
                None => true,
            })
            .map(|f| ComboOption {
                value: f.name,
                badge: f.filter_shape.map(|s| s.label_ko().to_string()),
            })
            .collect::<Vec<_>>()
    });

    let parsed_coe = Memo::new(move |_| {
        let p = |s: &RwSignal<String>| s.get().trim().parse::<f64>().unwrap_or(6.0).clamp(0.0, 8.0);
        CoeScores {
            clean_cup: p(&coe_clean_cup_str),
            sweetness: p(&coe_sweetness_str),
            acidity: p(&coe_acidity_str),
            mouthfeel: p(&coe_mouthfeel_str),
            flavor: p(&coe_flavor_str),
            aftertaste: p(&coe_aftertaste_str),
            balance: p(&coe_balance_str),
            overall: p(&coe_overall_str),
        }
    });

    let parsed_scores = Memo::new(move |_| match score_system.get() {
        ScoreSystem::Coe => CuppingScores::from_coe(parsed_coe.get()),
        ScoreSystem::Standard => CuppingScores {
            system: ScoreSystem::Standard,
            aroma: aroma_str
                .get()
                .trim()
                .parse::<f64>()
                .unwrap_or(3.0)
                .clamp(1.0, 5.0),
            acidity: acidity_str
                .get()
                .trim()
                .parse::<f64>()
                .unwrap_or(3.0)
                .clamp(1.0, 5.0),
            sweetness: sweetness_str
                .get()
                .trim()
                .parse::<f64>()
                .unwrap_or(3.0)
                .clamp(1.0, 5.0),
            bitterness: bitterness_str
                .get()
                .trim()
                .parse::<f64>()
                .unwrap_or(3.0)
                .clamp(1.0, 5.0),
            body: body_str
                .get()
                .trim()
                .parse::<f64>()
                .unwrap_or(3.0)
                .clamp(1.0, 5.0),
            overall_score: overall_score_str
                .get()
                .trim()
                .parse::<f64>()
                .unwrap_or(85.0)
                .clamp(0.0, 100.0),
            coe: None,
        },
    });

    let selected_bean_info = Memo::new(move |_| {
        let raw = bean_id.get();
        if raw == "__legacy__" {
            return legacy_bean.get().map(|lb| {
                (
                    lb.name,
                    lb.roastery,
                    lb.roast_date,
                    Some(lb.roast_level),
                    None::<String>,
                )
            });
        }
        let bid = Uuid::parse_str(raw.trim()).ok()?;
        beans.get().into_iter().find(|b| b.id == bid).map(|b| {
            (
                b.name,
                b.roastery,
                b.roast_date,
                b.roast_level,
                b.flavor_notes,
            )
        })
    });

    let apply_recipe_defaults = move |rid: Uuid, overwrite_equip: bool| {
        if let Some(r) = recipes.get_untracked().into_iter().find(|r| r.id == rid) {
            coffee_g.set(format_num(r.ref_coffee_g));
            water_g.set(format_num(r.ref_total_water_g()));
            if overwrite_equip || grinder.get_untracked().trim().is_empty() {
                grinder.set(r.grinder.unwrap_or_default());
            }
            if overwrite_equip || filter.get_untracked().trim().is_empty() {
                filter.set(r.filter.unwrap_or_default());
            }
            if let Some(t) = r.water_temp_max_c.or(r.water_temp_min_c) {
                water_temp_c.set(format_num(t));
            }
        }
    };

    let set_time_from_secs = move |total_opt: Option<u32>| match total_opt {
        Some(total) => {
            time_min.set((total / 60).to_string());
            time_sec.set(format!("{:02}", total % 60));
        }
        None => {
            time_min.set(String::new());
            time_sec.set(String::new());
        }
    };

    // Apply prefill passed from brew timer automatically.
    Effect::new(move |_| {
        if let Some(draft) = prefill.get() {
            editing_id.set(None);
            editing_brewed_at.set(None);
            legacy_bean.set(None);
            custom_consumed_date.set(false);
            consumed_date_str.set(today_local_date().format("%Y-%m-%d").to_string());
            recipe_id.set(draft.recipe_id.to_string());
            let first_bean = active_beans.get_untracked().first().map(|b| b.id);
            bean_id.set(first_bean.map(|id| id.to_string()).unwrap_or_default());
            grinder_setting.set(String::new());
            micron.set(String::new());
            yield_g.set(String::new());
            tds_percent_str.set(String::new());
            set_time_from_secs((draft.total_time_sec > 0).then_some(draft.total_time_sec));
            apply_recipe_defaults(draft.recipe_id, true);
            score_system.set(default_score_system.get_untracked());
            overall_score_str.set("85".to_string());
            aroma_str.set("3".to_string());
            acidity_str.set("3".to_string());
            sweetness_str.set("3".to_string());
            bitterness_str.set("3".to_string());
            body_str.set("3".to_string());
            for sig in [
                coe_clean_cup_str,
                coe_sweetness_str,
                coe_acidity_str,
                coe_mouthfeel_str,
                coe_flavor_str,
                coe_aftertaste_str,
                coe_balance_str,
                coe_overall_str,
            ] {
                sig.set("6".to_string());
            }
            tasting_notes.set(String::new());
            cupping_memo.set(String::new());
            show_form.set(true);
            prefill.set(None);
        }
    });

    let open_create = move |_| {
        on_clear_notify.run(());
        let first_recipe = recipes.get_untracked().first().cloned();
        let first_bean = active_beans.get_untracked().first().cloned();
        editing_id.set(None);
        editing_brewed_at.set(None);
        legacy_bean.set(None);
        custom_consumed_date.set(false);
        consumed_date_str.set(today_local_date().format("%Y-%m-%d").to_string());
        grinder.set(String::new());
        filter.set(String::new());
        if let Some(r) = first_recipe {
            recipe_id.set(r.id.to_string());
            apply_recipe_defaults(r.id, true);
        } else {
            recipe_id.set(String::new());
        }
        bean_id.set(first_bean.map(|b| b.id.to_string()).unwrap_or_default());
        grinder_setting.set(String::new());
        micron.set(String::new());
        set_time_from_secs(None);
        yield_g.set(String::new());
        tds_percent_str.set(String::new());
        score_system.set(default_score_system.get_untracked());
        overall_score_str.set("85".to_string());
        aroma_str.set("3".to_string());
        acidity_str.set("3".to_string());
        sweetness_str.set("3".to_string());
        bitterness_str.set("3".to_string());
        body_str.set("3".to_string());
        for sig in [
            coe_clean_cup_str,
            coe_sweetness_str,
            coe_acidity_str,
            coe_mouthfeel_str,
            coe_flavor_str,
            coe_aftertaste_str,
            coe_balance_str,
            coe_overall_str,
        ] {
            sig.set("6".to_string());
        }
        tasting_notes.set(String::new());
        cupping_memo.set(String::new());
        show_form.set(true);
    };

    let open_detail = move |note: CuppingNote| {
        detail_note.set(Some(note));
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
        detail_note.set(None);
    };

    let open_edit = move |note: CuppingNote| {
        on_clear_notify.run(());
        editing_id.set(Some(note.id));
        editing_brewed_at.set(Some(note.brewed_at));
        recipe_id.set(note.recipe_id.to_string());

        let created_date = note.created_at.format("%Y-%m-%d").to_string();
        let eff_consumed = note.effective_consumed_date();
        let is_custom = eff_consumed != created_date;
        custom_consumed_date.set(is_custom);
        consumed_date_str.set(eff_consumed);

        let is_active_match = note
            .bean_id
            .is_some_and(|bid| active_beans.get_untracked().iter().any(|b| b.id == bid));
        if is_active_match {
            legacy_bean.set(None);
            bean_id.set(note.bean_id.map(|id| id.to_string()).unwrap_or_default());
        } else {
            legacy_bean.set(Some(LegacyBeanFallback {
                id: note.bean_id,
                name: note.bean_name.clone(),
                roastery: note.roastery.clone(),
                roast_date: note.roast_date.clone(),
                roast_level: note.roast_level,
            }));
            bean_id.set("__legacy__".to_string());
        }

        grinder.set(note.actual_grinder.unwrap_or_default());
        filter.set(note.actual_filter.unwrap_or_default());
        grinder_setting.set(note.grinder_setting);
        micron.set(
            note.actual_micron
                .map(|v| v.to_string())
                .unwrap_or_default(),
        );
        water_temp_c.set(format_num(note.water_temp_c));
        set_time_from_secs(note.total_time_sec);
        coffee_g.set(format_num(note.actual_coffee_g));
        water_g.set(format_num(note.actual_water_g));
        yield_g.set(note.actual_yield_g.map(format_num).unwrap_or_default());
        tds_percent_str.set(note.tds_percent.map(format_tds).unwrap_or_default());
        score_system.set(note.scores.system);
        overall_score_str.set(format_num(note.scores.overall_score));
        aroma_str.set(format_num(note.scores.aroma));
        acidity_str.set(format_num(note.scores.acidity));
        sweetness_str.set(format_num(note.scores.sweetness));
        bitterness_str.set(format_num(note.scores.bitterness));
        body_str.set(format_num(note.scores.body));
        let coe = note.scores.coe.unwrap_or_default();
        coe_clean_cup_str.set(format_num(coe.clean_cup));
        coe_sweetness_str.set(format_num(coe.sweetness));
        coe_acidity_str.set(format_num(coe.acidity));
        coe_mouthfeel_str.set(format_num(coe.mouthfeel));
        coe_flavor_str.set(format_num(coe.flavor));
        coe_aftertaste_str.set(format_num(coe.aftertaste));
        coe_balance_str.set(format_num(coe.balance));
        coe_overall_str.set(format_num(coe.overall));
        tasting_notes.set(note.tasting_notes.unwrap_or_default());
        cupping_memo.set(note.cupping_memo.unwrap_or_default());
        show_form.set(true);
    };

    let live_tds_ey = Memo::new(move |_| {
        let raw_tds = tds_percent_str.get();
        let tds_opt = raw_tds
            .trim()
            .parse::<f64>()
            .ok()
            .filter(|&v| v.is_finite() && v > 0.0 && v <= 100.0);
        let ac_opt = coffee_g
            .get()
            .trim()
            .parse::<f64>()
            .ok()
            .filter(|&v| v.is_finite() && v > 0.0);
        let ay_opt = yield_g
            .get()
            .trim()
            .parse::<f64>()
            .ok()
            .filter(|&v| v.is_finite() && v > 0.0);
        let ey_opt = match (ay_opt, tds_opt, ac_opt) {
            (Some(ay), Some(tds), Some(ac)) => calculate_extraction_yield(ay, tds, ac),
            _ => None,
        };
        (tds_opt, ay_opt.is_some(), ey_opt)
    });

    let live_comparison = Memo::new(move |_| {
        let base = selected_recipe.get()?;
        let ac = coffee_g.get().trim().parse::<f64>().ok()?;
        let aw = water_g.get().trim().parse::<f64>().ok()?;
        let ay_opt = yield_g
            .get()
            .trim()
            .parse::<f64>()
            .ok()
            .filter(|&y| y > 0.0 && y.is_finite());

        let yield_ratio = ay_opt
            .filter(|_| ac > 0.0)
            .map(|y| format!("1 : {:.1}", y / ac));
        let yield_diff = ay_opt.and_then(|ay| base.ref_yield_diff_g(ay));
        let coffee_diff = ac - base.ref_coffee_g;
        let water_diff = aw - base.ref_total_water_g();
        let ratio = if ac > 0.0 {
            format!("1 : {:.1}", aw / ac)
        } else {
            "-".to_string()
        };
        Some((
            ratio,
            base.ref_ratio_formatted(),
            yield_ratio,
            coffee_diff,
            water_diff,
            yield_diff,
            base.ref_yield_range_formatted(),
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

        let raw_bid = bean_id.get_untracked();
        let (sel_bean_id, sel_bean_name, sel_roastery, sel_roast_date, sel_roast_level) = if raw_bid
            == "__legacy__"
        {
            match legacy_bean.get_untracked() {
                Some(lb) => (lb.id, lb.name, lb.roastery, lb.roast_date, lb.roast_level),
                None => {
                    on_notify.run(("제품(원두)을 선택해 주세요.".to_string(), true));
                    return;
                }
            }
        } else {
            let Ok(bid) = Uuid::parse_str(raw_bid.trim()) else {
                on_notify.run((
                    "저장된 제품(원두)을 선택해 주세요. (기물/원두 탭에서 먼저 등록)".to_string(),
                    true,
                ));
                return;
            };
            match beans.get_untracked().into_iter().find(|b| b.id == bid) {
                Some(b) => (
                    Some(b.id),
                    b.name,
                    b.roastery,
                    b.roast_date,
                    b.roast_level.unwrap_or(RoastLevel::Medium),
                ),
                None => {
                    on_notify.run(("선택한 제품(원두)을 찾을 수 없습니다.".to_string(), true));
                    return;
                }
            }
        };

        let setting_val = grinder_setting.get_untracked();
        if setting_val.trim().is_empty() {
            on_notify.run(("분쇄도를 입력해 주세요.".to_string(), true));
            return;
        }

        let consumed_opt = if custom_consumed_date.get_untracked() {
            let raw = consumed_date_str.get_untracked();
            if raw.trim().is_empty() {
                on_notify.run(("커피 섭취 일자를 선택해 주세요.".to_string(), true));
                return;
            }
            Some(raw.trim().to_string())
        } else {
            Some(today_local_date().format("%Y-%m-%d").to_string())
        };

        let temp = match water_temp_c.get_untracked().trim().parse::<f64>() {
            Ok(v) if (0.0..=100.0).contains(&v) => v,
            _ => {
                on_notify.run(("물 온도는 0~100°C 범위여야 합니다.".to_string(), true));
                return;
            }
        };
        let coffee_raw = coffee_g.get_untracked();
        if !has_valid_decimal_places(&coffee_raw, 1) {
            on_notify.run((
                "커피 양은 소수점 1째 자리까지 입력할 수 있습니다.".to_string(),
                true,
            ));
            return;
        }
        let ac = match coffee_raw.trim().parse::<f64>() {
            Ok(v) if v > 0.0 && v.is_finite() => v,
            _ => {
                on_notify.run(("커피 양은 0보다 큰 숫자여야 합니다.".to_string(), true));
                return;
            }
        };
        let water_raw = water_g.get_untracked();
        if !has_valid_decimal_places(&water_raw, 1) {
            on_notify.run((
                "물량은 소수점 1째 자리까지 입력할 수 있습니다.".to_string(),
                true,
            ));
            return;
        }
        let aw = match water_raw.trim().parse::<f64>() {
            Ok(v) if v > 0.0 && v.is_finite() => v,
            _ => {
                on_notify.run(("물량은 0보다 큰 숫자여야 합니다.".to_string(), true));
                return;
            }
        };
        let yield_opt = {
            let raw = yield_g.get_untracked();
            if raw.trim().is_empty() {
                None
            } else if !has_valid_decimal_places(&raw, 1) {
                on_notify.run((
                    "최종 추출량은 소수점 1째 자리까지 입력할 수 있습니다.".to_string(),
                    true,
                ));
                return;
            } else {
                match raw.trim().parse::<f64>() {
                    Ok(v) if v > 0.0 && v.is_finite() => Some(v),
                    _ => {
                        on_notify
                            .run(("최종 추출량은 0보다 큰 숫자여야 합니다.".to_string(), true));
                        return;
                    }
                }
            }
        };
        let tds_opt = {
            let raw = tds_percent_str.get_untracked();
            if raw.trim().is_empty() {
                None
            } else if !has_valid_decimal_places(&raw, 2) {
                on_notify.run((
                    "농도(TDS)는 소수점 2째 자리까지 입력할 수 있습니다.".to_string(),
                    true,
                ));
                return;
            } else {
                match raw.trim().parse::<f64>() {
                    Ok(v) if v.is_finite() && v > 0.0 && v <= 100.0 => Some(v),
                    _ => {
                        on_notify.run((
                            "농도(TDS)는 0보다 크고 100 이하인 숫자여야 합니다.".to_string(),
                            true,
                        ));
                        return;
                    }
                }
            }
        };
        let micron_opt = {
            let raw = micron.get_untracked();
            if raw.trim().is_empty() {
                None
            } else {
                match raw.trim().parse::<u32>() {
                    Ok(v) => Some(v),
                    Err(_) => {
                        on_notify.run(("마이크론은 정수(µm)여야 합니다.".to_string(), true));
                        return;
                    }
                }
            }
        };
        let time_opt = {
            let m_raw = time_min.get_untracked();
            let s_raw = time_sec.get_untracked();
            if m_raw.trim().is_empty() && s_raw.trim().is_empty() {
                None
            } else {
                let m = if m_raw.trim().is_empty() {
                    0u32
                } else {
                    match m_raw.trim().parse::<u32>() {
                        Ok(v) => v,
                        Err(_) => {
                            on_notify.run(("추출 시간(분)은 정수여야 합니다.".to_string(), true));
                            return;
                        }
                    }
                };
                let s = if s_raw.trim().is_empty() {
                    0u32
                } else {
                    match s_raw.trim().parse::<u32>() {
                        Ok(v) if v < 60 => v,
                        _ => {
                            on_notify.run((
                                "추출 시간(초)은 0~59 범위의 정수여야 합니다.".to_string(),
                                true,
                            ));
                            return;
                        }
                    }
                };
                Some(m.saturating_mul(60).saturating_add(s))
            }
        };

        let parse_score = |raw: &str, label: &str, min: f64, max: f64| -> Option<f64> {
            match raw.trim().parse::<f64>() {
                Ok(v) if v.is_finite() && (min..=max).contains(&v) => Some(v),
                _ => {
                    on_notify.run((
                        format!("{label} 점수는 {min}~{max} 범위의 숫자여야 합니다."),
                        true,
                    ));
                    None
                }
            }
        };
        let sc = match score_system.get_untracked() {
            ScoreSystem::Standard => {
                let Some(ov) = parse_score(&overall_score_str.get_untracked(), "종합", 0.0, 100.0)
                else {
                    return;
                };
                let Some(ar_sc) = parse_score(&aroma_str.get_untracked(), "아로마", 1.0, 5.0)
                else {
                    return;
                };
                let Some(ac_sc) = parse_score(&acidity_str.get_untracked(), "산미", 1.0, 5.0)
                else {
                    return;
                };
                let Some(sw_sc) = parse_score(&sweetness_str.get_untracked(), "단맛", 1.0, 5.0)
                else {
                    return;
                };
                let Some(bi_sc) = parse_score(&bitterness_str.get_untracked(), "쓴맛", 1.0, 5.0)
                else {
                    return;
                };
                let Some(bo_sc) =
                    parse_score(&body_str.get_untracked(), "바디감(무게감)", 1.0, 5.0)
                else {
                    return;
                };
                CuppingScores {
                    system: ScoreSystem::Standard,
                    aroma: ar_sc,
                    acidity: ac_sc,
                    sweetness: sw_sc,
                    bitterness: bi_sc,
                    body: bo_sc,
                    overall_score: ov,
                    coe: None,
                }
            }
            ScoreSystem::Coe => {
                let Some(clean_cup) =
                    parse_score(&coe_clean_cup_str.get_untracked(), "깨끗함", 0.0, 8.0)
                else {
                    return;
                };
                let Some(sweetness) =
                    parse_score(&coe_sweetness_str.get_untracked(), "단맛", 0.0, 8.0)
                else {
                    return;
                };
                let Some(acidity) = parse_score(&coe_acidity_str.get_untracked(), "산미", 0.0, 8.0)
                else {
                    return;
                };
                let Some(mouthfeel) =
                    parse_score(&coe_mouthfeel_str.get_untracked(), "바디·질감", 0.0, 8.0)
                else {
                    return;
                };
                let Some(flavor) = parse_score(&coe_flavor_str.get_untracked(), "풍미", 0.0, 8.0)
                else {
                    return;
                };
                let Some(aftertaste) =
                    parse_score(&coe_aftertaste_str.get_untracked(), "후미", 0.0, 8.0)
                else {
                    return;
                };
                let Some(balance) =
                    parse_score(&coe_balance_str.get_untracked(), "밸런스", 0.0, 8.0)
                else {
                    return;
                };
                let Some(overall) =
                    parse_score(&coe_overall_str.get_untracked(), "종합평가", 0.0, 8.0)
                else {
                    return;
                };
                CuppingScores::from_coe(CoeScores {
                    clean_cup,
                    sweetness,
                    acidity,
                    mouthfeel,
                    flavor,
                    aftertaste,
                    balance,
                    overall,
                })
            }
        };

        let target_id = editing_id.get_untracked();
        let brewed_at_val = editing_brewed_at.get_untracked();
        let client = api.get_untracked();
        let grinder_opt = non_empty_opt(grinder.get_untracked());
        let filter_opt = non_empty_opt(filter.get_untracked());
        let tasting_opt = non_empty_opt(tasting_notes.get_untracked());
        let memo_opt = non_empty_opt(cupping_memo.get_untracked());

        saving.set(true);
        leptos::task::spawn_local(async move {
            let result = match target_id {
                None => client
                    .create_note(&CreateCuppingNoteRequest {
                        recipe_id: rid,
                        brewed_at: None,
                        consumed_date: consumed_opt,
                        bean_id: sel_bean_id,
                        bean_name: sel_bean_name,
                        roastery: sel_roastery,
                        roast_date: sel_roast_date,
                        roast_level: sel_roast_level,
                        actual_grinder: grinder_opt,
                        actual_filter: filter_opt,
                        grinder_setting: setting_val,
                        actual_micron: micron_opt,
                        water_temp_c: temp,
                        total_time_sec: time_opt,
                        actual_coffee_g: ac,
                        actual_water_g: aw,
                        actual_yield_g: yield_opt,
                        tds_percent: tds_opt,
                        scores: sc,
                        tasting_notes: tasting_opt,
                        cupping_memo: memo_opt,
                    })
                    .await
                    .map(|_| "브루잉 노트를 저장했습니다."),
                Some(id) => client
                    .update_note(
                        id,
                        &UpdateCuppingNoteRequest {
                            recipe_id: rid,
                            brewed_at: brewed_at_val.unwrap_or_else(Utc::now),
                            consumed_date: consumed_opt,
                            bean_id: sel_bean_id,
                            bean_name: sel_bean_name,
                            roastery: sel_roastery,
                            roast_date: sel_roast_date,
                            roast_level: sel_roast_level,
                            actual_grinder: grinder_opt,
                            actual_filter: filter_opt,
                            grinder_setting: setting_val,
                            actual_micron: micron_opt,
                            water_temp_c: temp,
                            total_time_sec: time_opt,
                            actual_coffee_g: ac,
                            actual_water_g: aw,
                            actual_yield_g: yield_opt,
                            tds_percent: tds_opt,
                            scores: sc,
                            tasting_notes: tasting_opt,
                            cupping_memo: memo_opt,
                        },
                    )
                    .await
                    .map(|_| "브루잉 노트를 수정했습니다."),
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
                        on_notify.run((
                            "브루잉 노트를 삭제(소프트 삭제)했습니다.".to_string(),
                            false,
                        ));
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

    let close_editor = move |_| {
        on_clear_notify.run(());
        show_form.set(false);
    };

    view! {
        <section>
            <Show
                when=move || show_form.get()
                fallback=move || view! {
                    <div class="page-header">
                        <div>
                            <h1>"브루잉 노트"</h1>
                            <p>"보유 중인 원두와 레시피를 선택해 추출 변수, 농도(TDS)·수율, 맛 평가를 기록합니다."</p>
                        </div>
                        <button type="button" class="btn btn-primary" on:click=open_create>
                            "+ 새 브루잉 노트"
                        </button>
                    </div>

                    // Clean 2-tier Search & Filter panel
                    <search>
                        <div class="card filter-panel stack" style="margin-block-end: 1.25rem; gap: 0.85rem;">
                            // Tier 1: Text Search
                            <div class="search-row">
                                <div class="field search-field-select">
                                    <label for="note-search-field">"검색 항목"</label>
                                    <select
                                        id="note-search-field"
                                        prop:value=move || match search_field.get() {
                                            NoteSearchField::All => "all",
                                            NoteSearchField::Bean => "bean",
                                            NoteSearchField::Roastery => "roastery",
                                            NoteSearchField::Tasting => "tasting",
                                        }
                                        on:change=move |ev| search_field.set(NoteSearchField::from_str_opt(&event_target_value(&ev)))
                                    >
                                        <option value="all" prop:selected=move || search_field.get() == NoteSearchField::All>"통합 검색"</option>
                                        <option value="bean" prop:selected=move || search_field.get() == NoteSearchField::Bean>"제품 이름 (원두)"</option>
                                        <option value="roastery" prop:selected=move || search_field.get() == NoteSearchField::Roastery>"로스터리"</option>
                                        <option value="tasting" prop:selected=move || search_field.get() == NoteSearchField::Tasting>"향미 노트"</option>
                                    </select>
                                </div>
                                <div class="field grow">
                                    <label for="note-search-q">"검색어"</label>
                                    <input
                                        id="note-search-q"
                                        type="search"
                                        autocomplete="off"
                                        placeholder="검색어를 입력하세요..."
                                        prop:value=move || search_q.get()
                                        on:input=move |ev| search_q.set(event_target_value(&ev))
                                    />
                                </div>
                                <Show when=move || has_active_filters.get()>
                                    <button type="button" class="btn btn-sm" on:click=reset_filters>
                                        "필터 초기화"
                                    </button>
                                </Show>
                            </div>

                            // Tier 2: Select Filters & Sort
                            <div class="form-grid-3">
                                <div class="field">
                                    <label for="note-filter-recipe">"기준 레시피"</label>
                                    <SearchableSelect
                                        id="note-filter-recipe"
                                        selected_id=filter_recipe_id
                                        options=filter_recipe_options
                                        placeholder="전체 레시피 (검색·선택)"
                                        allow_clear=true
                                        clear_label="전체 레시피"
                                    />
                                </div>
                                <div class="field">
                                    <label for="note-filter-roast">"배전도"</label>
                                    <select
                                        id="note-filter-roast"
                                        prop:value=move || filter_roast.get()
                                        on:change=move |ev| filter_roast.set(event_target_value(&ev))
                                    >
                                        <option value="" prop:selected=move || filter_roast.get().is_empty()>"전체 배전도"</option>
                                        {RoastLevel::all()
                                            .into_iter()
                                            .map(|rl| view! {
                                                <option value=rl.as_str() prop:selected=move || filter_roast.get() == rl.as_str()>
                                                    {rl.label_ko()}
                                                </option>
                                            })
                                            .collect_view()}
                                    </select>
                                </div>
                                <div class="field">
                                    <label for="note-sort-by">"정렬 기준"</label>
                                    <select
                                        id="note-sort-by"
                                        prop:value=move || sort_by.get().as_str()
                                        on:change=move |ev| {
                                            if let Ok(s) = event_target_value(&ev).parse::<NoteSortBy>() {
                                                sort_by.set(s);
                                            }
                                        }
                                    >
                                        {NoteSortBy::all()
                                            .into_iter()
                                            .map(|s| view! {
                                                <option value=s.as_str() prop:selected=move || sort_by.get() == s>
                                                    {s.label_ko()}
                                                </option>
                                            })
                                            .collect_view()}
                                    </select>
                                </div>
                            </div>

                            // Tier 3 (collapsible): Date range filters
                            <details class="detail-disclosure">
                                <summary>"일자별 필터 (커피 섭취 일자 · 등록 일자)"</summary>
                                <div class="detail-disclosure-body form-grid-2">
                                    <div class="field">
                                        <label for="note-consumed-from">"커피 섭취 일자"</label>
                                        <div class="date-range-pair">
                                            <DateInput id="note-consumed-from" value=consumed_from aria_label="커피 섭취 시작일" />
                                            <span class="time-sep" aria-hidden="true">"~"</span>
                                            <DateInput id="note-consumed-to" value=consumed_to aria_label="커피 섭취 종료일" />
                                        </div>
                                    </div>
                                    <div class="field">
                                        <label for="note-created-from">"등록 일자"</label>
                                        <div class="date-range-pair">
                                            <DateInput id="note-created-from" value=created_from aria_label="등록 시작일" />
                                            <span class="time-sep" aria-hidden="true">"~"</span>
                                            <DateInput id="note-created-to" value=created_to aria_label="등록 종료일" />
                                        </div>
                                    </div>
                                </div>
                            </details>
                        </div>
                    </search>

                    {move || {
                        let list = filtered_notes.get();
                        let recipe_map = recipes.get();
                        if list.is_empty() {
                            view! {
                                <div class="empty-state">
                                    <p>{if notes.get().is_empty() {
                                        "기록된 브루잉 노트가 없습니다. 추출 후 첫 노트를 남겨 보세요."
                                    } else {
                                        "검색/필터 조건에 일치하는 브루잉 노트가 없습니다."
                                    }}</p>
                                </div>
                            }
                            .into_any()
                        } else {
                            view! {
                                <div class="stack">
                                    {list
                                        .into_iter()
                                        .map(|note| {
                                            let note_for_detail = note.clone();
                                            let note_for_edit = note.clone();
                                            let note_id = note.id;
                                            let bean_for_del = note.bean_name.clone();
                                            let base_recipe = recipe_map.iter().find(|r| r.id == note.recipe_id);
                                            let recipe_name = base_recipe
                                                .map(|r| r.name.clone())
                                                .unwrap_or_else(|| "알 수 없는 레시피".to_string());
                                            let eff_consumed = note.effective_consumed_date();
                                            let eff_consumed_title = eff_consumed.clone();
                                            let bean_title = note.bean_name.clone();
                                            let scores = note.scores;
                                            let note_tds = note.tds_percent;
                                            let note_ey = note.effective_extraction_yield();

                                            view! {
                                                <article class="card note-layout">
                                                    <div class="stack" style="gap: 0.65rem;">
                                                        <div>
                                                            <h2 class="card-title">
                                                                {bean_title}
                                                                " - "
                                                                <span class="nowrap">{eff_consumed_title}</span>
                                                            </h2>
                                                            <p class="card-meta" style="margin: 0.2rem 0 0;">
                                                                {format!("레시피: {recipe_name}")}
                                                            </p>
                                                        </div>

                                                        <div class="metric-strip">
                                                            <span class="metric-chip positive">{format!("섭취 {eff_consumed}")}</span>
                                                            {note.roastery.map(|r| view! {
                                                                <span class="metric-chip">{format!("로스터리 {r}")}</span>
                                                            })}
                                                            {note_tds.map(|t| view! {
                                                                <span class="metric-chip">{format!("TDS {}%", format_tds(t))}</span>
                                                            })}
                                                            {note_ey.map(|ey| view! {
                                                                <span class="metric-chip positive">{format!("수율 {}", format_extraction_yield(ey))}</span>
                                                            })}
                                                        </div>

                                                        <div class="metric-strip">
                                                            {match scores.system {
                                                                ScoreSystem::Coe => {
                                                                    let coe = scores.coe.unwrap_or_default();
                                                                    view! {
                                                                        <span class="metric-chip positive">{format!("CoE 종합 {}", format_num(coe.total_score()))}</span>
                                                                        {coe.as_axes().into_iter().map(|(lbl, v)| view! {
                                                                            <span class="metric-chip">{format!("{lbl} {}", format_num(v))}</span>
                                                                        }).collect_view()}
                                                                    }.into_any()
                                                                }
                                                                ScoreSystem::Standard => view! {
                                                                    <span class="metric-chip positive">{format!("종합 {}", format_num(scores.overall_score))}</span>
                                                                    <span class="metric-chip">{format!("아로마 {}", format_num(scores.aroma))}</span>
                                                                    <span class="metric-chip">{format!("산미 {}", format_num(scores.acidity))}</span>
                                                                    <span class="metric-chip">{format!("단맛 {}", format_num(scores.sweetness))}</span>
                                                                    <span class="metric-chip">{format!("쓴맛 {}", format_num(scores.bitterness))}</span>
                                                                    <span class="metric-chip">{format!("바디감(무게감) {}", format_num(scores.body))}</span>
                                                                }.into_any(),
                                                            }}
                                                        </div>

                                                        {note.cupping_memo.map(|m| view! {
                                                            <p class="card-meta" style="margin: 0;">{format!("커피 메모: {m}")}</p>
                                                        })}

                                                        <div class="row">
                                                            <button
                                                                type="button"
                                                                class="btn btn-sm"
                                                                on:click=move |_| open_detail(note_for_detail.clone())
                                                            >
                                                                "자세히 보기"
                                                            </button>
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
                                                                    set_confirm_title.set("브루잉 노트 삭제".to_string());
                                                                    set_confirm_message.set(format!(
                                                                        "'{bean_for_del}' 브루잉 노트를 삭제하시겠습니까?"
                                                                    ));
                                                                    set_confirm_open.set(true);
                                                                }
                                                            >
                                                                "삭제"
                                                            </button>
                                                        </div>
                                                    </div>
                                                    <RadarChart scores=scores />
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
                        <h1>{move || if editing_id.get().is_some() { "브루잉 노트 수정" } else { "새 브루잉 노트 작성" }}</h1>
                        <p>"보유 중인 원두와 레시피를 선택해 실제 추출 변수, 농도(TDS)·수율 및 맛 평가를 기록합니다."</p>
                    </div>
                    <button type="button" class="btn" on:click=close_editor>
                        "← 목록으로"
                    </button>
                </div>

                <form class="card stack" autocomplete="off" on:submit=handle_submit>

                    // Group 1: Recipe & Bean (searchable dropdowns, no D+N days suffix)
                    <div class="form-grid-2">
                        <div class="field">
                            <label for="note-recipe">"기준 레시피 *"</label>
                            <SearchableSelect
                                id="note-recipe"
                                selected_id=recipe_id
                                options=editor_recipe_options
                                placeholder="기준 레시피 검색·선택..."
                                required=true
                                on_select=Callback::new(move |val: String| {
                                    if let Ok(rid) = Uuid::parse_str(val.trim()) {
                                        apply_recipe_defaults(rid, editing_id.get_untracked().is_none());
                                    }
                                })
                            />
                        </div>

                        <div class="field">
                            <label for="note-saved-bean">"원두 선택 *"</label>
                            <SearchableSelect
                                id="note-saved-bean"
                                selected_id=bean_id
                                options=editor_bean_options
                                placeholder="보유 중인 원두 검색·선택..."
                                required=true
                            />
                            <Show when=move || active_beans.get().is_empty() && legacy_bean.get().is_none()>
                                <span class="hint-warn">"보유 중인 원두가 없습니다. '원두 관리' 탭에서 원두를 먼저 등록해 주세요."</span>
                            </Show>
                        </div>
                    </div>

                    {move || selected_bean_info.get().map(|(_, roastery, roast_date, roast_level, flavor)| {
                        let today = today_local_date();
                        let elapsed = roast_date
                            .as_deref()
                            .and_then(|d| chrono::NaiveDate::parse_from_str(d.trim(), "%Y-%m-%d").ok())
                            .map(|d| format_roast_elapsed((today - d).num_days()));
                        let has_any = roastery.is_some() || roast_date.is_some() || roast_level.is_some() || flavor.is_some();
                        has_any.then(|| view! {
                            <div class="metric-strip">
                                {roastery.map(|r| view! { <span class="metric-chip">{r}</span> })}
                                {roast_date.map(|d| view! { <span class="metric-chip">{format!("로스팅 {d}")}</span> })}
                                {elapsed.map(|el| view! { <span class="metric-chip positive">{el}</span> })}
                                {roast_level.map(|rl| view! { <span class="metric-chip">{rl.label_ko()}</span> })}
                                {flavor.map(|fl| view! { <span class="metric-chip">{format!("향미: {fl}")}</span> })}
                            </div>
                        })
                    })}

                    // Consumed date (defaults to registration date unless user overrides)
                    <div class="row" style="gap: 1rem;">
                        <label class="checkbox-inline" for="note-custom-consumed">
                            <input
                                id="note-custom-consumed"
                                type="checkbox"
                                class="checkbox-custom"
                                prop:checked=move || custom_consumed_date.get()
                                on:change=move |ev| custom_consumed_date.set(event_target_checked(&ev))
                            />
                            <span>"커피 섭취 일자 직접 지정 (기본: 등록 일자와 동일)"</span>
                        </label>
                        <Show when=move || custom_consumed_date.get()>
                            <div style="min-width: 240px;">
                                <DateInput
                                    id="note-consumed-date"
                                    value=consumed_date_str
                                    required=true
                                    aria_label="커피 섭취 일자"
                                />
                            </div>
                        </Show>
                    </div>

                    // 4 Collapsible Brewing Note Categories (Grind & Filter, Brew Variables, Tasting Scores, Notes & Memo)
                    <details class="bean-category-details" open>
                        <summary class="bean-category-summary">
                            <span class="bean-category-title">"기물 · 분쇄 조건 (Grind & Filter)"</span>
                            <span class="category-summary-meta">
                                {move || {
                                    let s = grinder_setting.get();
                                    let s = s.trim();
                                    if s.is_empty() { String::new() } else { s.to_string() }
                                }}
                            </span>
                        </summary>
                        <div class="bean-category-body">
                            <div class="form-grid-2">
                                <div class="field">
                                    <label for="note-grinder">"그라인더"</label>
                                    <ComboBox
                                        id="note-grinder"
                                        value=grinder
                                        options=grinder_options
                                        placeholder="선택 또는 변경 입력"
                                        auto_save=true
                                    />
                                </div>
                                <div class="field">
                                    <label for="note-filter">"필터"</label>
                                    <ComboBox
                                        id="note-filter"
                                        value=filter
                                        options=filter_options
                                        placeholder="선택 또는 변경 입력"
                                        auto_save=true
                                    />
                                </div>
                                <div class="field">
                                    <label for="note-grinder-setting">"분쇄도 *"</label>
                                    <input
                                        id="note-grinder-setting"
                                        type="text"
                                        autocomplete="off"
                                        required
                                        placeholder="예: 24 클릭 / 7.5"
                                        prop:value=move || grinder_setting.get()
                                        on:input=move |ev| grinder_setting.set(event_target_value(&ev))
                                    />
                                </div>
                                <div class="field">
                                    <label for="note-micron">"마이크론 (µm)"</label>
                                    <input
                                        id="note-micron"
                                        type="number"
                                        autocomplete="off"
                                        step="1"
                                        min="1"
                                        placeholder="예: 680"
                                        prop:value=move || micron.get()
                                        on:input=move |ev| micron.set(event_target_value(&ev))
                                    />
                                </div>
                            </div>
                        </div>
                    </details>

                    <details class="bean-category-details" open>
                        <summary class="bean-category-summary">
                            <span class="bean-category-title">"추출 변수 · 수율 계산 (Brew Variables)"</span>
                            <span class="category-summary-meta">
                                {move || format!("{}g / {}g", coffee_g.get().trim(), water_g.get().trim())}
                            </span>
                        </summary>
                        <div class="bean-category-body stack">
                            <div class="form-grid-2">
                                <div class="field">
                                    <label for="note-temp">"물 온도 (°C) *"</label>
                                    <input
                                        id="note-temp"
                                        type="number"
                                        autocomplete="off"
                                        step="0.5"
                                        min="0"
                                        max="100"
                                        required
                                        prop:value=move || water_temp_c.get()
                                        on:input=move |ev| water_temp_c.set(event_target_value(&ev))
                                    />
                                </div>
                                <div class="field">
                                    <label for="note-time-min">"총 추출 시간 (분 : 초)"</label>
                                    <div class="time-pair">
                                        <input
                                            id="note-time-min"
                                            type="number"
                                            autocomplete="off"
                                            step="1"
                                            min="0"
                                            placeholder="분"
                                            aria-label="추출 시간 분"
                                            prop:value=move || time_min.get()
                                            on:input=move |ev| time_min.set(event_target_value(&ev))
                                        />
                                        <span class="time-sep" aria-hidden="true">":"</span>
                                        <input
                                            id="note-time-sec"
                                            type="number"
                                            autocomplete="off"
                                            step="1"
                                            min="0"
                                            max="59"
                                            placeholder="초"
                                            aria-label="추출 시간 초"
                                            prop:value=move || time_sec.get()
                                            on:input=move |ev| time_sec.set(event_target_value(&ev))
                                        />
                                    </div>
                                </div>
                                <div class="field">
                                    <label for="note-coffee">"커피 양 (g) *"</label>
                                    <DecimalInput
                                        id="note-coffee"
                                        value=coffee_g
                                        decimals=1
                                        min=0.1
                                        required=true
                                        placeholder="예: 16.0"
                                    />
                                </div>
                                <div class="field">
                                    <label for="note-water">"물량 (g) *"</label>
                                    <DecimalInput
                                        id="note-water"
                                        value=water_g
                                        decimals=1
                                        min=0.1
                                        required=true
                                        placeholder="예: 240.0"
                                    />
                                </div>
                                <div class="field">
                                    <label for="note-yield">"최종 추출량 (g)"</label>
                                    <DecimalInput
                                        id="note-yield"
                                        value=yield_g
                                        decimals=1
                                        min=0.1
                                        placeholder="예: 210.0"
                                    />
                                </div>
                                <div class="field">
                                    <label for="note-tds">"농도 · TDS (%) (선택)"</label>
                                    <DecimalInput
                                        id="note-tds"
                                        value=tds_percent_str
                                        decimals=2
                                        min=0.01
                                        max=100.0
                                        placeholder="예: 1.38"
                                    />
                                </div>
                            </div>

                            {move || {
                                let cmp = live_comparison.get();
                                let (tds_opt, has_yield, ey_opt) = live_tds_ey.get();
                                if cmp.is_none() && tds_opt.is_none() {
                                    return None;
                                }
                                Some(view! {
                                    <div class="metric-strip">
                                        {cmp.map(|(ratio, ref_r, yield_r, c_diff, w_diff, y_diff, ref_yield)| view! {
                                            <span class="metric-chip">{format!("레시피 비율 {ref_r}")}</span>
                                            <span class="metric-chip positive">{format!("추출 비율 {ratio}")}</span>
                                            {yield_r.map(|yr| view! { <span class="metric-chip positive">{format!("최종 수율비 {yr}")}</span> })}
                                            <span class="metric-chip warn">{format!("커피 오차 {}", format_signed_diff_g(c_diff))}</span>
                                            <span class="metric-chip warn">{format!("물량 오차 {}", format_signed_diff_g(w_diff))}</span>
                                            {y_diff.map(|yd| view! {
                                                <span class="metric-chip warn">{format!("추출량 오차 {}", format_signed_diff_g(yd))}</span>
                                            })}
                                            {ref_yield.filter(|_| y_diff.is_none()).map(|ry| view! {
                                                <span class="metric-chip">{format!("레시피 추출량 {ry}")}</span>
                                            })}
                                        })}
                                        {tds_opt.map(|tds| view! {
                                            <span class="metric-chip">{format!("TDS {}%", format_tds(tds))}</span>
                                        })}
                                        {ey_opt.map(|ey| view! {
                                            <span class="metric-chip positive">{format!("수율 {} (자동 저장)", format_extraction_yield(ey))}</span>
                                        })}
                                        {(tds_opt.is_some() && !has_yield).then(|| view! {
                                            <span class="metric-chip warn">"수율 계산을 위해 최종 추출량(g)을 입력해 주세요."</span>
                                        })}
                                    </div>
                                })
                            }}
                        </div>
                    </details>

                    <details class="bean-category-details" open>
                        <summary class="bean-category-summary">
                            <span class="bean-category-title">"맛 평가 (Tasting Scores)"</span>
                            <span class="category-summary-meta">
                                {move || score_system.get().label_ko()}
                            </span>
                        </summary>
                        <div class="bean-category-body stack" style="gap: 0.9rem;">
                            <div class="row-between" style="flex-wrap: wrap; gap: 0.5rem;">
                                <strong>"맛 평가 기준"</strong>
                                <div class="time-mode-toggle" role="group" aria-label="맛 평가 기준 선택">
                                    {ScoreSystem::all().into_iter().map(|sys| {
                                        view! {
                                            <button
                                                type="button"
                                                class=move || if score_system.get() == sys { "time-mode-btn active" } else { "time-mode-btn" }
                                                aria-pressed=move || if score_system.get() == sys { "true" } else { "false" }
                                                on:click=move |_| score_system.set(sys)
                                            >
                                                {sys.label_ko()}
                                            </button>
                                        }
                                    }).collect_view()}
                                </div>
                            </div>

                            <Show when=move || score_system.get() == ScoreSystem::Coe>
                                <div class="metric-strip">
                                    {move || {
                                        let coe = parsed_coe.get();
                                        view! {
                                            <span class="metric-chip">
                                                {format!(
                                                    "8항목 합계 {} + 기본 36점",
                                                    format_num(coe.sum())
                                                )}
                                            </span>
                                            <span class="metric-chip positive">
                                                {format!("CoE 종합 점수 {} / 100", format_num(coe.total_score()))}
                                            </span>
                                        }
                                    }}
                                </div>
                            </Show>

                            <div class="note-layout">
                                {move || match score_system.get() {
                                    ScoreSystem::Standard => view! {
                                        <div class="form-grid-2">
                                            <div class="field">
                                                <label for="note-overall-score">"종합 점수 (0 ~ 100)"</label>
                                                <input
                                                    id="note-overall-score"
                                                    type="number"
                                                    autocomplete="off"
                                                    min="0"
                                                    max="100"
                                                    step="0.1"
                                                    required
                                                    placeholder="예: 88.5"
                                                    prop:value=move || overall_score_str.get()
                                                    on:input=move |ev| overall_score_str.set(event_target_value(&ev))
                                                />
                                            </div>
                                            <div class="field">
                                                <label for="note-score-aroma">"아로마 (1 ~ 5)"</label>
                                                <input
                                                    id="note-score-aroma"
                                                    type="number"
                                                    autocomplete="off"
                                                    min="1"
                                                    max="5"
                                                    step="0.5"
                                                    required
                                                    prop:value=move || aroma_str.get()
                                                    on:input=move |ev| aroma_str.set(event_target_value(&ev))
                                                />
                                            </div>
                                            <div class="field">
                                                <label for="note-score-acidity">"산미 (1 ~ 5)"</label>
                                                <input
                                                    id="note-score-acidity"
                                                    type="number"
                                                    autocomplete="off"
                                                    min="1"
                                                    max="5"
                                                    step="0.5"
                                                    required
                                                    prop:value=move || acidity_str.get()
                                                    on:input=move |ev| acidity_str.set(event_target_value(&ev))
                                                />
                                            </div>
                                            <div class="field">
                                                <label for="note-score-sweetness">"단맛 (1 ~ 5)"</label>
                                                <input
                                                    id="note-score-sweetness"
                                                    type="number"
                                                    autocomplete="off"
                                                    min="1"
                                                    max="5"
                                                    step="0.5"
                                                    required
                                                    prop:value=move || sweetness_str.get()
                                                    on:input=move |ev| sweetness_str.set(event_target_value(&ev))
                                                />
                                            </div>
                                            <div class="field">
                                                <label for="note-score-bitterness">"쓴맛 (1 ~ 5)"</label>
                                                <input
                                                    id="note-score-bitterness"
                                                    type="number"
                                                    autocomplete="off"
                                                    min="1"
                                                    max="5"
                                                    step="0.5"
                                                    required
                                                    prop:value=move || bitterness_str.get()
                                                    on:input=move |ev| bitterness_str.set(event_target_value(&ev))
                                                />
                                            </div>
                                            <div class="field">
                                                <label for="note-score-body">"바디감(무게감) (1 ~ 5)"</label>
                                                <input
                                                    id="note-score-body"
                                                    type="number"
                                                    autocomplete="off"
                                                    min="1"
                                                    max="5"
                                                    step="0.5"
                                                    required
                                                    prop:value=move || body_str.get()
                                                    on:input=move |ev| body_str.set(event_target_value(&ev))
                                                />
                                            </div>
                                        </div>
                                    }.into_any(),
                                    ScoreSystem::Coe => {
                                        let items = [
                                            ("clean_cup", "깨끗함", "잡미와 결점 없이 투명한 맛", coe_clean_cup_str),
                                            ("sweetness", "단맛", "잘 익은 과일에서 오는 단맛", coe_sweetness_str),
                                            ("acidity", "산미", "밝고 상큼한 정도와 질", coe_acidity_str),
                                            ("mouthfeel", "바디·질감", "입안에서 느끼는 무게와 촉감", coe_mouthfeel_str),
                                            ("flavor", "풍미", "맛과 향의 종합적인 인상", coe_flavor_str),
                                            ("aftertaste", "후미", "삼킨 뒤 남는 풍미의 질과 길이", coe_aftertaste_str),
                                            ("balance", "밸런스", "각 요소의 어우러짐", coe_balance_str),
                                            ("overall", "종합평가", "전반적인 커피의 평가", coe_overall_str),
                                        ];
                                        view! {
                                            <div class="form-grid-2">
                                                {items.into_iter().map(|(key, label, desc, sig)| {
                                                    let input_id = format!("note-coe-{key}");
                                                    let help_id = format!("note-coe-help-{key}");
                                                    view! {
                                                        <div class="field">
                                                            <label for=input_id.clone()>{format!("{label} (0 ~ 8)")}</label>
                                                            <input
                                                                id=input_id
                                                                type="number"
                                                                autocomplete="off"
                                                                min="0"
                                                                max="8"
                                                                step="0.5"
                                                                required
                                                                aria-describedby=help_id.clone()
                                                                prop:value=move || sig.get()
                                                                on:input=move |ev| sig.set(event_target_value(&ev))
                                                            />
                                                            <span id=help_id class="hint">{desc}</span>
                                                        </div>
                                                    }
                                                }).collect_view()}
                                            </div>
                                        }.into_any()
                                    }
                                }}
                                {move || view! { <RadarChart scores=parsed_scores.get() /> }}
                            </div>
                        </div>
                    </details>

                    <details class="bean-category-details" open>
                        <summary class="bean-category-summary">
                            <span class="bean-category-title">"향미 노트 · 커피 메모 (Notes & Memo)"</span>
                        </summary>
                        <div class="bean-category-body stack">
                            <div class="field">
                                <label for="note-tasting">"향미 노트"</label>
                                <textarea
                                    id="note-tasting"
                                    placeholder="예: 자스민, 복숭아, 꿀..."
                                    prop:value=move || tasting_notes.get()
                                    on:input=move |ev| tasting_notes.set(event_target_value(&ev))
                                ></textarea>
                            </div>
                            <div class="field">
                                <label for="note-cupping-memo">"커피 메모"</label>
                                <textarea
                                    id="note-cupping-memo"
                                    placeholder="느낀 점, 여운, 다음 브루잉 아이디어 등..."
                                    prop:value=move || cupping_memo.get()
                                    on:input=move |ev| cupping_memo.set(event_target_value(&ev))
                                ></textarea>
                            </div>
                        </div>
                    </details>

                    <div class="row" style="justify-content: flex-end;">
                        <button type="button" class="btn" on:click=close_editor>
                            "취소"
                        </button>
                        <button type="submit" class="btn btn-primary" disabled=move || saving.get()>
                            {move || if saving.get() { "저장 중..." } else { "노트 저장" }}
                        </button>
                    </div>
                </form>
            </Show>


            <dialog
                node_ref=detail_dialog_ref
                class="confirm-dialog note-detail-dialog"
                aria-labelledby="note-detail-title"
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
                on:close=move |_| detail_note.set(None)
            >
                {move || detail_note.get().map(|n| {
                    let n_for_edit = n.clone();
                    let recipe_map = recipes.get();
                    let base_recipe = recipe_map.iter().find(|r| r.id == n.recipe_id);
                    let recipe_name = base_recipe
                        .map(|r| r.name.clone())
                        .unwrap_or_else(|| "알 수 없는 레시피".to_string());
                    let eff_consumed = n.effective_consumed_date();
                    let created_date = n.created_at.format("%Y-%m-%d").to_string();
                    let ratio_str = n.actual_ratio_formatted();
                    let yield_ratio_str = n.yield_ratio_formatted();
                    let metrics = base_recipe.map(|r| n.metrics(r));
                    let scores = n.scores;
                    view! {
                        <div class="row-between" style="gap: 0.75rem; align-items: flex-start;">
                            <h2 id="note-detail-title" class="card-title" style="margin: 0; font-size: 1.2rem;">
                                {format!("{} - {eff_consumed}", n.bean_name)}
                            </h2>
                            <button type="button" class="btn btn-sm" on:click=move |_| close_detail()>
                                "닫기"
                            </button>
                        </div>

                        <details class="bean-category-details" open>
                            <summary class="bean-category-summary">
                                <span class="bean-category-title">"기본 정보"</span>
                            </summary>
                            <div class="bean-category-body">
                                <dl class="detail-dl">
                                    <div>
                                        <dt>"기준 레시피"</dt>
                                        <dd>{recipe_name}</dd>
                                    </div>
                                    <div>
                                        <dt>"로스터리"</dt>
                                        <dd>{n.roastery.clone().unwrap_or_else(|| "-".to_string())}</dd>
                                    </div>
                                    <div>
                                        <dt>"배전도"</dt>
                                        <dd>{n.roast_level.label_ko()}</dd>
                                    </div>
                                    <div>
                                        <dt>"로스팅 날짜"</dt>
                                        <dd>{n.roast_date.clone().unwrap_or_else(|| "-".to_string())}</dd>
                                    </div>
                                    <div>
                                        <dt>"커피 섭취 일자"</dt>
                                        <dd>{eff_consumed}</dd>
                                    </div>
                                    <div>
                                        <dt>"등록 일자"</dt>
                                        <dd>{created_date}</dd>
                                    </div>
                                </dl>
                            </div>
                        </details>

                        <details class="bean-category-details" open>
                            <summary class="bean-category-summary">
                                <span class="bean-category-title">"추출 조건 · 수율"</span>
                            </summary>
                            <div class="bean-category-body">
                                <dl class="detail-dl">
                                    <div>
                                        <dt>"그라인더"</dt>
                                        <dd>{n.actual_grinder.clone().unwrap_or_else(|| "-".to_string())}</dd>
                                    </div>
                                    <div>
                                        <dt>"분쇄도"</dt>
                                        <dd>{n.grinder_setting.clone()}</dd>
                                    </div>
                                    <div>
                                        <dt>"마이크론"</dt>
                                        <dd>{n.actual_micron.map(|m| format!("{m}µm")).unwrap_or_else(|| "-".to_string())}</dd>
                                    </div>
                                    <div>
                                        <dt>"필터"</dt>
                                        <dd>{n.actual_filter.clone().unwrap_or_else(|| "-".to_string())}</dd>
                                    </div>
                                    <div>
                                        <dt>"물 온도"</dt>
                                        <dd>{format!("{}°C", format_num(n.water_temp_c))}</dd>
                                    </div>
                                    <div>
                                        <dt>"총 추출 시간"</dt>
                                        <dd>{n.total_time_sec.map(format_duration_mmss).unwrap_or_else(|| "-".to_string())}</dd>
                                    </div>
                                    <div>
                                        <dt>"커피 양"</dt>
                                        <dd>
                                            {match metrics.as_ref() {
                                                Some(m) => format!("{}g ({})", format_num(n.actual_coffee_g), format_signed_diff_g(m.coffee_diff_g)),
                                                None => format!("{}g", format_num(n.actual_coffee_g)),
                                            }}
                                        </dd>
                                    </div>
                                    <div>
                                        <dt>"물량"</dt>
                                        <dd>
                                            {match metrics.as_ref() {
                                                Some(m) => format!("{}g ({})", format_num(n.actual_water_g), format_signed_diff_g(m.water_diff_g)),
                                                None => format!("{}g", format_num(n.actual_water_g)),
                                            }}
                                        </dd>
                                    </div>
                                    <div>
                                        <dt>"추출 비율"</dt>
                                        <dd>{ratio_str}</dd>
                                    </div>
                                    <div>
                                        <dt>"최종 추출량"</dt>
                                        <dd>
                                            {match (n.actual_yield_g, yield_ratio_str, metrics.as_ref().and_then(|m| m.yield_diff_g)) {
                                                (Some(y), Some(yr), Some(yd)) => format!("{}g ({yr}, 오차 {})", format_num(y), format_signed_diff_g(yd)),
                                                (Some(y), Some(yr), None) => format!("{}g ({yr})", format_num(y)),
                                                (Some(y), None, _) => format!("{}g", format_num(y)),
                                                _ => "-".to_string(),
                                            }}
                                        </dd>
                                    </div>
                                    <div>
                                        <dt>"농도 (TDS)"</dt>
                                        <dd>{n.tds_percent.map(|t| format!("{}%", format_tds(t))).unwrap_or_else(|| "-".to_string())}</dd>
                                    </div>
                                    <div>
                                        <dt>"수율 (EY)"</dt>
                                        <dd>{n.effective_extraction_yield().map(format_extraction_yield).unwrap_or_else(|| "-".to_string())}</dd>
                                    </div>
                                </dl>
                            </div>
                        </details>

                        <details class="bean-category-details" open>
                            <summary class="bean-category-summary">
                                <span class="bean-category-title">"맛 평가"</span>
                            </summary>
                            <div class="bean-category-body">
                                <div class="note-layout">
                                    <div class="metric-strip">
                                        {match scores.system {
                                            ScoreSystem::Coe => {
                                                let coe = scores.coe.unwrap_or_default();
                                                view! {
                                                    <span class="metric-chip positive">{format!("CoE 종합 {}", format_num(coe.total_score()))}</span>
                                                    {coe.as_axes().into_iter().map(|(lbl, v)| view! {
                                                        <span class="metric-chip">{format!("{lbl} {}", format_num(v))}</span>
                                                    }).collect_view()}
                                                }.into_any()
                                            }
                                            ScoreSystem::Standard => view! {
                                                <span class="metric-chip positive">{format!("종합 {}", format_num(scores.overall_score))}</span>
                                                <span class="metric-chip">{format!("아로마 {}", format_num(scores.aroma))}</span>
                                                <span class="metric-chip">{format!("산미 {}", format_num(scores.acidity))}</span>
                                                <span class="metric-chip">{format!("단맛 {}", format_num(scores.sweetness))}</span>
                                                <span class="metric-chip">{format!("쓴맛 {}", format_num(scores.bitterness))}</span>
                                                <span class="metric-chip">{format!("바디감(무게감) {}", format_num(scores.body))}</span>
                                            }.into_any(),
                                        }}
                                    </div>
                                    <RadarChart scores=scores />
                                </div>
                            </div>
                        </details>

                        {(n.tasting_notes.is_some() || n.cupping_memo.is_some()).then(|| view! {
                            <details class="bean-category-details" open>
                                <summary class="bean-category-summary">
                                    <span class="bean-category-title">"향미 노트 · 커피 메모"</span>
                                </summary>
                                <div class="bean-category-body stack">
                                    {n.tasting_notes.clone().map(|t| view! {
                                        <div class="sub-panel stack" style="gap: 0.25rem;">
                                            <strong style="font-size: 0.85rem; color: var(--text-muted);">"향미 노트"</strong>
                                            <p style="margin: 0; white-space: pre-wrap;">{t}</p>
                                        </div>
                                    })}
                                    {n.cupping_memo.clone().map(|m| view! {
                                        <div class="sub-panel stack" style="gap: 0.25rem;">
                                            <strong style="font-size: 0.85rem; color: var(--text-muted);">"커피 메모"</strong>
                                            <p style="margin: 0; white-space: pre-wrap;">{m}</p>
                                        </div>
                                    })}
                                </div>
                            </details>
                        })}

                        <div class="dialog-actions">
                            <button
                                type="button"
                                class="btn btn-sm"
                                on:click=move |_| {
                                    close_detail();
                                    open_edit(n_for_edit.clone());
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

fn format_num(value: f64) -> String {
    if (value - value.round()).abs() < 1e-6 {
        format!("{:.0}", value.round())
    } else {
        format!("{value:.1}")
    }
}

fn format_tds(value: f64) -> String {
    let s = format!("{value:.2}");
    if let Some(stripped) = s.strip_suffix('0') {
        if let Some(int_part) = stripped.strip_suffix(".0") {
            int_part.to_string()
        } else {
            stripped.to_string()
        }
    } else {
        s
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
