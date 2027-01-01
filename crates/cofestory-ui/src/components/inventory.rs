use chrono::NaiveDate;
use cofestory_core::{
    Bean, BeanFieldConfig, BeanFilterState, BeanSortBy, BeanType, BlendComponent,
    CreateBeanRequest, CreateEquipmentRequest, DripperShape, EquipmentItem, EquipmentKind,
    FilterShape, GrinderCalibrationPoint, GrinderClickCalibration, RoastLevel, Roastery,
    UpdateBeanRequest, UpdateEquipmentRequest, UserPreferences, format_click,
    parse_archive_number_query, reorder_custom_ids, sort_beans,
};
use leptos::prelude::*;
use uuid::Uuid;

use crate::api::ApiClient;
use crate::components::confirm_dialog::ConfirmDialog;
use crate::components::date_input::DateInput;
use crate::components::decimal_input::{
    DecimalInput, has_valid_decimal_places, sanitize_decimal_input, step_decimal_value,
};
use crate::components::info_tip::InfoTip;
use crate::components::roastery_combobox::RoasteryComboBox;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum BeanFieldCategory {
    Crop,
    Roast,
    Quality,
}

impl BeanFieldCategory {
    const fn title_ko(self) -> &'static str {
        match self {
            Self::Crop => "생두 · 산지 정보 (Crop Info)",
            Self::Roast => "로스팅 정보 (Roast Info)",
            Self::Quality => "원두 품질 지표 (Bean Qualities)",
        }
    }
}

fn has_any_bean_crop_visible(bf: &BeanFieldConfig) -> bool {
    bf.crop_country
        || bf.crop_region
        || bf.crop_farm_producer
        || bf.crop_variety
        || bf.crop_process
        || bf.crop_altitude
        || bf.crop_lot_id
        || bf.crop_year
        || bf.crop_harvest_date
}

fn has_any_bean_roast_visible(bf: &BeanFieldConfig) -> bool {
    bf.roast_date
        || bf.roast_roaster_name
        || bf.roast_roaster_type
        || bf.roast_level
        || bf.roast_lot_id
        || bf.roast_duration
        || bf.roast_recommended_degassing_date
}

fn has_any_bean_quality_visible(bf: &BeanFieldConfig) -> bool {
    bf.quality_roaster_indicators
        || bf.quality_roast_color
        || bf.quality_moisture
        || bf.quality_bulk_density
        || bf.quality_true_density
        || bf.quality_avg_bean_diameter
        || bf.quality_screen_size
        || bf.quality_size_grade
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum BeanListFilter {
    Active,
    Archived,
    All,
}

impl BeanListFilter {
    fn as_str(self) -> &'static str {
        match self {
            Self::Active => "active",
            Self::Archived => "archived",
            Self::All => "all",
        }
    }

    fn from_str_opt(s: &str) -> Self {
        match s {
            "archived" => Self::Archived,
            "all" => Self::All,
            _ => Self::Active,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum BeanSearchField {
    All,
    Name,
    Roastery,
    Flavor,
}

impl BeanSearchField {
    fn as_str(self) -> &'static str {
        match self {
            Self::All => "all",
            Self::Name => "name",
            Self::Roastery => "roastery",
            Self::Flavor => "flavor",
        }
    }

    fn from_str_opt(s: &str) -> Self {
        match s {
            "name" => Self::Name,
            "roastery" => Self::Roastery,
            "flavor" => Self::Flavor,
            _ => Self::All,
        }
    }
}

#[derive(Debug, Clone)]
struct BlendRowDraft {
    key: u64,
    origin_name: String,
    percentage: String,
}

/// Returns today's calendar date in the user's local timezone (wasm32) or UTC (native tests).
pub(crate) fn today_local_date() -> NaiveDate {
    #[cfg(target_arch = "wasm32")]
    {
        let now = js_sys::Date::new_0();
        let y = now.get_full_year() as i32;
        let m = now.get_month() + 1;
        let d = now.get_date();
        NaiveDate::from_ymd_opt(y, m, d).unwrap_or_else(|| chrono::Utc::now().date_naive())
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        chrono::Utc::now().date_naive()
    }
}

pub(crate) fn format_roast_elapsed(days: i64) -> String {
    if days == 0 {
        "오늘 로스팅".to_string()
    } else if days > 0 {
        format!("로스팅 후 {days}일 경과")
    } else {
        format!("로스팅 D{days}")
    }
}

fn format_degassing_status(days_until: i64) -> String {
    if days_until > 0 {
        format!("디게싱 D-{days_until}")
    } else if days_until == 0 {
        "오늘 디게싱 권장".to_string()
    } else {
        "디게싱 완료".to_string()
    }
}

fn safe_external_url(raw: &str) -> Option<String> {
    let trimmed = raw.trim();
    if trimmed.starts_with("https://") || trimmed.starts_with("http://") {
        Some(trimmed.to_string())
    } else {
        None
    }
}

/// Parses a grinder click count of at least `min` with at most one decimal place.
fn parse_click_input(raw: &str, min: f64) -> Option<f64> {
    let trimmed = raw.trim();
    if trimmed.is_empty() || !has_valid_decimal_places(trimmed, 1) {
        return None;
    }
    trimmed
        .parse::<f64>()
        .ok()
        .filter(|v| v.is_finite() && *v >= min)
}

fn format_half_score(value: f64) -> String {
    if (value - value.round()).abs() < 1e-6 {
        format!("{:.0}", value.round())
    } else {
        format!("{value:.1}")
    }
}

#[component]
pub fn EquipmentView(
    api: RwSignal<ApiClient>,
    equipment: RwSignal<Vec<EquipmentItem>>,
    on_reload: Callback<()>,
    on_notify: Callback<(String, bool)>,
    on_clear_notify: Callback<()>,
) -> impl IntoView {
    let form_ref = NodeRef::<leptos::html::Form>::new();
    let show_form = RwSignal::new(false);
    let filter_kind = RwSignal::new(Option::<EquipmentKind>::None);
    let search_q = RwSignal::new(String::new());
    let filter_dripper_shape = RwSignal::new(String::new());
    let filter_filter_shape = RwSignal::new(String::new());

    let editing_id = RwSignal::new(Option::<Uuid>::None);
    let kind = RwSignal::new(EquipmentKind::Grinder);
    let name = RwSignal::new(String::new());
    let is_switch = RwSignal::new(false);
    let dripper_shape = RwSignal::new(String::new());
    let filter_shape = RwSignal::new(String::new());
    let max_clicks_str = RwSignal::new(String::new());
    let cal_c1 = RwSignal::new(String::new());
    let cal_m1 = RwSignal::new(String::new());
    let cal_c2 = RwSignal::new(String::new());
    let cal_m2 = RwSignal::new(String::new());
    let cal_c3 = RwSignal::new(String::new());
    let cal_m3 = RwSignal::new(String::new());
    let memo = RwSignal::new(String::new());
    let saving = RwSignal::new(false);

    // Grinder detail modal & interactive click <-> micron calculator state
    let detail_grinder = RwSignal::new(Option::<EquipmentItem>::None);
    let grinder_detail_dialog_ref = NodeRef::<leptos::html::Dialog>::new();
    let calc_click_str = RwSignal::new(String::new());
    let calc_micron_str = RwSignal::new(String::new());
    let calc_exact_info = RwSignal::new(Option::<(f64, f64, u32, bool)>::None);

    let (confirm_open, set_confirm_open) = signal(false);
    let (confirm_title, set_confirm_title) = signal(String::new());
    let (confirm_message, set_confirm_message) = signal(String::new());
    let delete_target = RwSignal::new(Option::<Uuid>::None);

    let reset_form = move || {
        editing_id.set(None);
        kind.set(EquipmentKind::Grinder);
        name.set(String::new());
        is_switch.set(false);
        dripper_shape.set(String::new());
        filter_shape.set(String::new());
        max_clicks_str.set(String::new());
        cal_c1.set(String::new());
        cal_m1.set(String::new());
        cal_c2.set(String::new());
        cal_m2.set(String::new());
        cal_c3.set(String::new());
        cal_m3.set(String::new());
        memo.set(String::new());
        #[cfg(target_arch = "wasm32")]
        if let Some(form) = form_ref.get_untracked() {
            form.reset();
        }
    };

    let populate_eq_form = move |item: EquipmentItem| {
        editing_id.set(Some(item.id));
        kind.set(item.kind);
        name.set(item.name);
        is_switch.set(item.is_switch);
        dripper_shape.set(
            item.dripper_shape
                .map(|s| s.as_str().to_string())
                .unwrap_or_default(),
        );
        filter_shape.set(
            item.filter_shape
                .map(|s| s.as_str().to_string())
                .unwrap_or_default(),
        );
        if let Some(cal) = item.grinder_calibration {
            max_clicks_str.set(cal.max_clicks.map(format_click).unwrap_or_default());
            let mut pts = cal.calibration_points;
            pts.sort_by(|a, b| a.click.total_cmp(&b.click));
            if let Some(p0) = pts.first() {
                cal_c1.set(format_click(p0.click));
                cal_m1.set(p0.micron.to_string());
            } else {
                cal_c1.set(String::new());
                cal_m1.set(String::new());
            }
            if let Some(p1) = pts.get(1) {
                cal_c2.set(format_click(p1.click));
                cal_m2.set(p1.micron.to_string());
            } else {
                cal_c2.set(String::new());
                cal_m2.set(String::new());
            }
            if let Some(p2) = pts.get(2) {
                cal_c3.set(format_click(p2.click));
                cal_m3.set(p2.micron.to_string());
            } else {
                cal_c3.set(String::new());
                cal_m3.set(String::new());
            }
        } else {
            max_clicks_str.set(String::new());
            cal_c1.set(String::new());
            cal_m1.set(String::new());
            cal_c2.set(String::new());
            cal_m2.set(String::new());
            cal_c3.set(String::new());
            cal_m3.set(String::new());
        }
        memo.set(item.memo.unwrap_or_default());
    };

    let open_grinder_detail = move |item: EquipmentItem| {
        if let Some(ref cal) = item.grinder_calibration
            && cal.is_calculable()
        {
            let mut pts = cal.calibration_points.clone();
            pts.sort_by(|a, b| a.click.total_cmp(&b.click));
            let initial_click = pts.get(1).map(|p| p.click).unwrap_or(0.0);
            calc_click_str.set(format_click(initial_click));
            calc_micron_str.set(
                cal.micron_for_click_rounded(initial_click)
                    .map(|m| m.to_string())
                    .unwrap_or_default(),
            );
        } else {
            calc_click_str.set("0".to_string());
            calc_micron_str.set(String::new());
        }
        calc_exact_info.set(None);
        detail_grinder.set(Some(item));
        if let Some(el) = grinder_detail_dialog_ref.get() {
            #[cfg(target_arch = "wasm32")]
            {
                let dialog: &web_sys::HtmlDialogElement = &el;
                let _ = dialog.set_attribute("closedby", "none");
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

    let close_grinder_detail = move || {
        if let Some(el) = grinder_detail_dialog_ref.get() {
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
        detail_grinder.set(None);
    };

    let handle_submit = move |ev: leptos::ev::SubmitEvent| {
        ev.prevent_default();
        if saving.get_untracked() {
            return;
        }
        let name_val = name.get_untracked();
        if name_val.trim().is_empty() {
            on_notify.run(("기물 이름을 입력해 주세요.".to_string(), true));
            return;
        }
        let k = kind.get_untracked();
        let sw = k == EquipmentKind::Dripper && is_switch.get_untracked();
        let d_shape = if k == EquipmentKind::Dripper {
            dripper_shape
                .get_untracked()
                .trim()
                .parse::<DripperShape>()
                .ok()
        } else {
            None
        };
        let f_shape = if k == EquipmentKind::Filter {
            filter_shape
                .get_untracked()
                .trim()
                .parse::<FilterShape>()
                .ok()
        } else {
            None
        };
        let grinder_calibration = if k == EquipmentKind::Grinder {
            let max_raw = max_clicks_str.get_untracked();
            let raw_pairs = [
                (cal_c1.get_untracked(), cal_m1.get_untracked()),
                (cal_c2.get_untracked(), cal_m2.get_untracked()),
                (cal_c3.get_untracked(), cal_m3.get_untracked()),
            ];
            let any_point = raw_pairs
                .iter()
                .any(|(c, m)| !c.trim().is_empty() || !m.trim().is_empty());
            let max_opt = if max_raw.trim().is_empty() {
                None
            } else {
                match parse_click_input(&max_raw, 1.0) {
                    Some(v) => Some(v),
                    None => {
                        on_notify.run((
                            "최대 클릭 수는 1 이상이며 소수점 첫째 자리까지 입력할 수 있습니다."
                                .to_string(),
                            true,
                        ));
                        return;
                    }
                }
            };
            if max_opt.is_none() && !any_point {
                None
            } else if !any_point {
                Some(GrinderClickCalibration {
                    max_clicks: max_opt,
                    calibration_points: Vec::new(),
                })
            } else {
                let Some(max_c) = max_opt else {
                    on_notify.run((
                        "기준점을 입력할 때 최대 클릭 수도 함께 입력해 주세요.".to_string(),
                        true,
                    ));
                    return;
                };
                let mut pts = Vec::with_capacity(3);
                for (i, (c_raw, m_raw)) in raw_pairs.iter().enumerate() {
                    if c_raw.trim().is_empty() || m_raw.trim().is_empty() {
                        on_notify.run((
                            "캘리브레이션을 저장하려면 기준점 3개의 클릭 수와 마이크론을 모두 입력해 주세요."
                                .to_string(),
                            true,
                        ));
                        return;
                    }
                    let Some(click) = parse_click_input(c_raw, 0.0) else {
                        on_notify.run((
                            format!(
                                "기준점 {}의 클릭 수는 0 이상이며 소수점 첫째 자리까지 입력할 수 있습니다.",
                                i + 1
                            ),
                            true,
                        ));
                        return;
                    };
                    let Ok(micron) = m_raw.trim().parse::<u32>() else {
                        on_notify.run((
                            format!("기준점 {}의 마이크론은 0 이상의 정수여야 합니다.", i + 1),
                            true,
                        ));
                        return;
                    };
                    pts.push(GrinderCalibrationPoint { click, micron });
                }
                let cal = GrinderClickCalibration {
                    max_clicks: Some(max_c),
                    calibration_points: pts,
                };
                if cal.validate().is_err() {
                    on_notify.run((
                        "기준점 3개의 클릭 수는 서로 다르고 최대 클릭 수 이하여야 하며, 클릭 수가 커질수록 마이크론도 커져야 합니다."
                            .to_string(),
                        true,
                    ));
                    return;
                }
                cal.normalized()
            }
        } else {
            None
        };
        let memo_opt = non_empty(memo.get_untracked());
        let target = editing_id.get_untracked();
        let client = api.get_untracked();

        saving.set(true);
        leptos::task::spawn_local(async move {
            let res = match target {
                None => client
                    .create_equipment(&CreateEquipmentRequest {
                        kind: k,
                        name: name_val,
                        is_switch: sw,
                        dripper_shape: d_shape,
                        filter_shape: f_shape,
                        grinder_calibration,
                        memo: memo_opt,
                    })
                    .await
                    .map(|_| "기물을 등록했습니다."),
                Some(id) => client
                    .update_equipment(
                        id,
                        &UpdateEquipmentRequest {
                            kind: k,
                            name: name_val,
                            is_switch: sw,
                            dripper_shape: d_shape,
                            filter_shape: f_shape,
                            grinder_calibration,
                            memo: memo_opt,
                        },
                    )
                    .await
                    .map(|_| "기물을 수정했습니다."),
            };
            saving.set(false);
            match res {
                Ok(msg) => {
                    reset_form();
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
                match client.delete_equipment(id).await {
                    Ok(()) => {
                        on_notify.run(("기물을 삭제했습니다.".to_string(), false));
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

    let has_eq_filters = Memo::new(move |_| {
        !search_q.get().trim().is_empty()
            || !filter_dripper_shape.get().is_empty()
            || !filter_filter_shape.get().is_empty()
            || filter_kind.get().is_some()
    });

    let filtered = Memo::new(move |_| {
        let f_kind = filter_kind.get();
        let q = search_q.get().trim().to_lowercase();
        let d_filter = filter_dripper_shape.get();
        let fl_filter = filter_filter_shape.get();

        equipment
            .get()
            .into_iter()
            .filter(|e| {
                if f_kind.is_some_and(|k| e.kind != k) {
                    return false;
                }
                if !d_filter.is_empty() {
                    if e.kind != EquipmentKind::Dripper {
                        return false;
                    }
                    if d_filter == "none" {
                        if e.dripper_shape.is_some() {
                            return false;
                        }
                    } else if e.dripper_shape.map(|s| s.as_str()) != Some(d_filter.as_str()) {
                        return false;
                    }
                }
                if !fl_filter.is_empty() {
                    if e.kind != EquipmentKind::Filter {
                        return false;
                    }
                    if fl_filter == "none" {
                        if e.filter_shape.is_some() {
                            return false;
                        }
                    } else if e.filter_shape.map(|s| s.as_str()) != Some(fl_filter.as_str()) {
                        return false;
                    }
                }
                if !q.is_empty() {
                    let shape_txt = e
                        .dripper_shape
                        .map(|s| s.label_ko())
                        .or_else(|| e.filter_shape.map(|s| s.label_ko()))
                        .unwrap_or("");
                    let hay = [
                        e.name.as_str(),
                        e.memo.as_deref().unwrap_or(""),
                        e.kind.label_ko(),
                        shape_txt,
                    ]
                    .join(" ")
                    .to_lowercase();
                    if !hay.contains(&q) {
                        return false;
                    }
                }
                true
            })
            .collect::<Vec<_>>()
    });

    let open_create_eq = move |_| {
        on_clear_notify.run(());
        reset_form();
        show_form.set(true);
    };

    let close_editor_eq = move |_| {
        on_clear_notify.run(());
        reset_form();
        show_form.set(false);
    };

    view! {
        <section class="stack">
            <Show
                when=move || show_form.get()
                fallback=move || view! {
                    <div class="page-header">
                        <div>
                            <h1>"기물 관리"</h1>
                        </div>
                        <button type="button" class="btn btn-primary" on:click=open_create_eq>
                            "+ 기물 추가"
                        </button>
                    </div>

                    // Equipment Search & Shape Filters
                    <search>
                        <div class="card filter-panel stack" style="gap: 0.75rem;">
                            <div class="search-row">
                                <div class="field grow">
                                    <label for="eq-search">"기물 검색 (이름 · 타입 · 메모)"</label>
                                    <input
                                        id="eq-search"
                                        type="search"
                                        autocomplete="off"
                                        placeholder="예: V60, 콘, 플랫바텀, C40..."
                                        prop:value=move || search_q.get()
                                        on:input=move |ev| search_q.set(event_target_value(&ev))
                                    />
                                </div>
                                <Show when=move || has_eq_filters.get()>
                                    <button
                                        type="button"
                                        class="btn btn-sm"
                                        on:click=move |_| {
                                            filter_kind.set(None);
                                            search_q.set(String::new());
                                            filter_dripper_shape.set(String::new());
                                            filter_filter_shape.set(String::new());
                                        }
                                    >
                                        "필터 초기화"
                                    </button>
                                </Show>
                            </div>
                            <div class="form-grid-2">
                                <div class="field">
                                    <label for="eq-filter-dripper-shape">"드리퍼 타입 필터"</label>
                                    <select
                                        id="eq-filter-dripper-shape"
                                        prop:value=move || filter_dripper_shape.get()
                                        on:change=move |ev| {
                                            let val = event_target_value(&ev);
                                            filter_dripper_shape.set(val.clone());
                                            if val.is_empty() {
                                                if filter_kind.get_untracked() == Some(EquipmentKind::Dripper) {
                                                    filter_kind.set(None);
                                                }
                                            } else {
                                                filter_kind.set(Some(EquipmentKind::Dripper));
                                                filter_filter_shape.set(String::new());
                                            }
                                        }
                                    >
                                        <option value="" prop:selected=move || filter_dripper_shape.get().is_empty()>"전체"</option>
                                        {DripperShape::all()
                                            .into_iter()
                                            .map(|s| view! {
                                                <option value=s.as_str() prop:selected=move || filter_dripper_shape.get() == s.as_str()>
                                                    {s.label_ko()}
                                                </option>
                                            })
                                            .collect_view()}
                                        <option value="none" prop:selected=move || filter_dripper_shape.get() == "none">"미지정"</option>
                                    </select>
                                </div>
                                <div class="field">
                                    <label for="eq-filter-filter-shape">"필터 타입 필터"</label>
                                    <select
                                        id="eq-filter-filter-shape"
                                        prop:value=move || filter_filter_shape.get()
                                        on:change=move |ev| {
                                            let val = event_target_value(&ev);
                                            filter_filter_shape.set(val.clone());
                                            if val.is_empty() {
                                                if filter_kind.get_untracked() == Some(EquipmentKind::Filter) {
                                                    filter_kind.set(None);
                                                }
                                            } else {
                                                filter_kind.set(Some(EquipmentKind::Filter));
                                                filter_dripper_shape.set(String::new());
                                            }
                                        }
                                    >
                                        <option value="" prop:selected=move || filter_filter_shape.get().is_empty()>"전체"</option>
                                        {FilterShape::all()
                                            .into_iter()
                                            .map(|s| view! {
                                                <option value=s.as_str() prop:selected=move || filter_filter_shape.get() == s.as_str()>
                                                    {s.label_ko()}
                                                </option>
                                            })
                                            .collect_view()}
                                        <option value="none" prop:selected=move || filter_filter_shape.get() == "none">"미지정"</option>
                                    </select>
                                </div>
                            </div>
                            <div class="row">
                                <button
                                    type="button"
                                    class=move || if filter_kind.get().is_none() { "chip-btn active" } else { "chip-btn" }
                                    on:click=move |_| {
                                        filter_kind.set(None);
                                        filter_dripper_shape.set(String::new());
                                        filter_filter_shape.set(String::new());
                                    }
                                >
                                    "전체"
                                </button>
                                {EquipmentKind::all()
                                    .into_iter()
                                    .map(|k| {
                                        view! {
                                            <button
                                                type="button"
                                                class=move || if filter_kind.get() == Some(k) { "chip-btn active" } else { "chip-btn" }
                                                on:click=move |_| {
                                                    filter_kind.set(Some(k));
                                                    if k != EquipmentKind::Dripper {
                                                        filter_dripper_shape.set(String::new());
                                                    }
                                                    if k != EquipmentKind::Filter {
                                                        filter_filter_shape.set(String::new());
                                                    }
                                                }
                                            >
                                                {k.label_ko()}
                                            </button>
                                        }
                                    })
                                    .collect_view()}
                            </div>
                        </div>
                    </search>

                    {move || {
                        let items = filtered.get();
                        if items.is_empty() {
                            view! {
                                <div class="empty-state">
                                    <p>{if equipment.get().is_empty() {
                                        "등록된 기물이 없습니다. '+ 기물 추가'를 눌러 추가하거나 레시피 입력 시 자동으로 저장됩니다."
                                    } else {
                                        "검색/필터 조건에 일치하는 기물이 없습니다."
                                    }}</p>
                                </div>
                            }.into_any()
                        } else {
                            view! {
                                <div class="card-grid">
                                    {items
                                        .into_iter()
                                        .map(|item| {
                                            let detail_item = item.clone();
                                            let edit_item = item.clone();
                                            let del_id = item.id;
                                            let del_name = item.name.clone();
                                            let is_grinder = item.kind == EquipmentKind::Grinder;
                                            let cal_chip = if is_grinder {
                                                item.grinder_calibration.as_ref().and_then(|c| {
                                                    if c.is_calculable() {
                                                        c.max_clicks.map(|max_c| (format!("최대 {}클릭 · 캘리브레이션됨", format_click(max_c)), true))
                                                    } else {
                                                        c.max_clicks.map(|max_c| (format!("최대 {}클릭", format_click(max_c)), false))
                                                    }
                                                })
                                            } else {
                                                None
                                            };
                                            view! {
                                                <article class="card stack" style="gap: 0.65rem;">
                                                    <div class="metric-strip">
                                                        <span class="metric-chip">{item.kind.label_ko()}</span>
                                                        {item.dripper_shape.map(|s| view! {
                                                            <span class="metric-chip positive">{s.short_label_ko()}</span>
                                                        })}
                                                        {item.filter_shape.map(|s| view! {
                                                            <span class="metric-chip positive">{s.label_ko()}</span>
                                                        })}
                                                        {item.is_switch.then(|| view! {
                                                            <span class="metric-chip warn">"스위치"</span>
                                                        })}
                                                        {cal_chip.map(|(txt, ready)| view! {
                                                            <span class=if ready { "metric-chip positive" } else { "metric-chip" }>{txt}</span>
                                                        })}
                                                    </div>
                                                    <h3 class="card-title">{item.name}</h3>
                                                    {item.memo.map(|m| view! { <p class="card-meta" style="margin: 0;">{m}</p> })}
                                                    <div class="row" style="margin-block-start: auto;">
                                                        {is_grinder.then(|| view! {
                                                            <button
                                                                type="button"
                                                                class="btn btn-sm btn-primary"
                                                                on:click=move |_| open_grinder_detail(detail_item.clone())
                                                            >
                                                                "자세히 보기"
                                                            </button>
                                                        })}
                                                        <button
                                                            type="button"
                                                            class="btn btn-sm"
                                                            on:click=move |_| {
                                                                on_clear_notify.run(());
                                                                populate_eq_form(edit_item.clone());
                                                                show_form.set(true);
                                                            }
                                                        >
                                                            "수정"
                                                        </button>
                                                        <button
                                                            type="button"
                                                            class="btn btn-sm btn-danger"
                                                            on:click=move |_| {
                                                                delete_target.set(Some(del_id));
                                                                set_confirm_title.set("기물 삭제".to_string());
                                                                set_confirm_message.set(format!("'{del_name}' 기물을 삭제하시겠습니까?"));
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
                            }.into_any()
                        }
                    }}
                }
            >
                <div class="editor-header">
                    <div>
                        <h1>{move || if editing_id.get().is_some() { "기물 수정" } else { "새 기물 추가" }}</h1>
                    </div>
                    <button type="button" class="btn" on:click=close_editor_eq>
                        "← 목록으로"
                    </button>
                </div>

                <form node_ref=form_ref class="card stack" autocomplete="off" on:submit=handle_submit>
                    <div class="form-grid-2">
                        <div class="field">
                            <label for="eq-kind">"종류 *"</label>
                            <select
                                id="eq-kind"
                                prop:value=move || kind.get().as_str()
                                on:change=move |ev| {
                                    if let Ok(k) = event_target_value(&ev).parse::<EquipmentKind>() {
                                        kind.set(k);
                                    }
                                }
                            >
                                {EquipmentKind::all()
                                    .into_iter()
                                    .map(|k| {
                                        view! {
                                            <option value=k.as_str() prop:selected=move || kind.get() == k>
                                                {k.label_ko()}
                                            </option>
                                        }
                                    })
                                    .collect_view()}
                            </select>
                        </div>
                        <div class="field">
                            <label for="eq-name">"이름 *"</label>
                            <input
                                id="eq-name"
                                type="text"
                                autocomplete="off"
                                required
                                placeholder="예: Hario Switch 02 / Comandante C40 / Cafec Abaca"
                                prop:value=move || name.get()
                                on:input=move |ev| name.set(event_target_value(&ev))
                            />
                        </div>
                        <Show when=move || kind.get() == EquipmentKind::Dripper>
                            <div class="field">
                                <label for="eq-dripper-shape">"드리퍼 타입 (선택)"</label>
                                <select
                                    id="eq-dripper-shape"
                                    prop:value=move || dripper_shape.get()
                                    on:change=move |ev| dripper_shape.set(event_target_value(&ev))
                                >
                                    <option value="" prop:selected=move || dripper_shape.get().is_empty()>"선택 안 함"</option>
                                    {DripperShape::all()
                                        .into_iter()
                                        .map(|s| {
                                            view! {
                                                <option value=s.as_str() prop:selected=move || dripper_shape.get() == s.as_str()>
                                                    {s.label_ko()}
                                                </option>
                                            }
                                        })
                                        .collect_view()}
                                </select>
                            </div>
                        </Show>
                        <Show when=move || kind.get() == EquipmentKind::Filter>
                            <div class="field">
                                <label for="eq-filter-shape">"필터 타입 (선택)"</label>
                                <select
                                    id="eq-filter-shape"
                                    prop:value=move || filter_shape.get()
                                    on:change=move |ev| filter_shape.set(event_target_value(&ev))
                                >
                                    <option value="" prop:selected=move || filter_shape.get().is_empty()>"선택 안 함"</option>
                                    {FilterShape::all()
                                        .into_iter()
                                        .map(|s| {
                                            view! {
                                                <option value=s.as_str() prop:selected=move || filter_shape.get() == s.as_str()>
                                                    {s.label_ko()}
                                                </option>
                                            }
                                        })
                                        .collect_view()}
                                </select>
                            </div>
                        </Show>
                        <div class=move || if kind.get() == EquipmentKind::Grinder { "field field-full" } else { "field" }>
                            <label for="eq-memo">"메모"</label>
                            <input
                                id="eq-memo"
                                type="text"
                                autocomplete="off"
                                placeholder="버 교체, 재질, 특징 등..."
                                prop:value=move || memo.get()
                                on:input=move |ev| memo.set(event_target_value(&ev))
                            />
                        </div>
                    </div>

                    <Show when=move || kind.get() == EquipmentKind::Grinder>
                        <div class="sub-panel stack" style="gap: 0.7rem;">
                            <div class="label-with-tip">
                                <strong>"클릭 · 마이크론 캘리브레이션 (선택)"</strong>
                                <InfoTip id="tip-grinder-cal" label="캘리브레이션 설명" text="최대 클릭 수와 기준점 3개를 입력하면 자세히 보기에서 클릭과 마이크론을 서로 변환할 수 있습니다." />
                            </div>
                            <div class="field" style="max-width: 220px;">
                                <label for="eq-grinder-max-clicks">"최대 클릭 수"</label>
                                <DecimalInput
                                    id="eq-grinder-max-clicks"
                                    value=max_clicks_str
                                    decimals=1
                                    min=1.0
                                    step_units=1
                                    placeholder="예: 60"
                                />
                            </div>
                            <div class="grinder-cal-grid">
                                <div class="grinder-cal-row">
                                    <span class="grinder-cal-label">"기준점 1"</span>
                                    <div class="field">
                                        <label for="eq-cal-c1">"클릭 수"</label>
                                        <DecimalInput id="eq-cal-c1" value=cal_c1 decimals=1 min=0.0 step_units=1 placeholder="예: 10" />
                                    </div>
                                    <div class="field">
                                        <label for="eq-cal-m1">"마이크론 (µm)"</label>
                                        <input id="eq-cal-m1" type="number" autocomplete="off" min="0" step="1" placeholder="예: 300" prop:value=move || cal_m1.get() on:input=move |ev| cal_m1.set(event_target_value(&ev)) />
                                    </div>
                                </div>
                                <div class="grinder-cal-row">
                                    <span class="grinder-cal-label">"기준점 2"</span>
                                    <div class="field">
                                        <label for="eq-cal-c2">"클릭 수"</label>
                                        <DecimalInput id="eq-cal-c2" value=cal_c2 decimals=1 min=0.0 step_units=1 placeholder="예: 25" />
                                    </div>
                                    <div class="field">
                                        <label for="eq-cal-m2">"마이크론 (µm)"</label>
                                        <input id="eq-cal-m2" type="number" autocomplete="off" min="0" step="1" placeholder="예: 750" prop:value=move || cal_m2.get() on:input=move |ev| cal_m2.set(event_target_value(&ev)) />
                                    </div>
                                </div>
                                <div class="grinder-cal-row">
                                    <span class="grinder-cal-label">"기준점 3"</span>
                                    <div class="field">
                                        <label for="eq-cal-c3">"클릭 수"</label>
                                        <DecimalInput id="eq-cal-c3" value=cal_c3 decimals=1 min=0.0 step_units=1 placeholder="예: 40" />
                                    </div>
                                    <div class="field">
                                        <label for="eq-cal-m3">"마이크론 (µm)"</label>
                                        <input id="eq-cal-m3" type="number" autocomplete="off" min="0" step="1" placeholder="예: 1200" prop:value=move || cal_m3.get() on:input=move |ev| cal_m3.set(event_target_value(&ev)) />
                                    </div>
                                </div>
                            </div>
                        </div>
                    </Show>

                    <Show when=move || kind.get() == EquipmentKind::Dripper>
                        <label class="checkbox-inline" for="eq-is-switch">
                            <input
                                id="eq-is-switch"
                                type="checkbox"
                                class="checkbox-custom"
                                prop:checked=move || is_switch.get()
                                on:change=move |ev| is_switch.set(event_target_checked(&ev))
                            />
                            <span>"스위치 / 침출식 밸브 드리퍼 (예: Hario Switch, Clever)"</span>
                        </label>
                    </Show>

                    <div class="row" style="justify-content: flex-end;">
                        <button type="button" class="btn" on:click=close_editor_eq>
                            "취소"
                        </button>
                        <button type="submit" class="btn btn-primary" disabled=move || saving.get()>
                            {move || if saving.get() { "저장 중..." } else if editing_id.get().is_some() { "기물 수정 저장" } else { "기물 저장" }}
                        </button>
                    </div>
                </form>
            </Show>

            <dialog
                node_ref=grinder_detail_dialog_ref
                class="confirm-dialog grinder-detail-dialog"
                aria-labelledby="grinder-detail-title"
                on:cancel=move |ev: web_sys::Event| ev.prevent_default()
                on:close=move |_| detail_grinder.set(None)
            >
                {move || detail_grinder.get().map(|item| {
                    let edit_target = item.clone();
                    let cal_opt = item.grinder_calibration.clone();
                    let max_clicks = cal_opt.as_ref().and_then(|c| c.max_clicks);
                    let is_calculable = cal_opt.as_ref().is_some_and(GrinderClickCalibration::is_calculable);
                    let cal_store = StoredValue::new(cal_opt.clone().filter(GrinderClickCalibration::is_calculable));
                    let range_chip = cal_opt.as_ref().and_then(|c| c.micron_range());
                    let sorted_pts = cal_opt
                        .as_ref()
                        .filter(|c| c.is_calculable())
                        .map(|c| {
                            let mut pts = c.calibration_points.clone();
                            pts.sort_by(|a, b| a.click.total_cmp(&b.click));
                            pts
                        });

                    let update_from_click = move |raw: String| {
                        let micron = raw.trim().parse::<f64>().ok().and_then(|c_val| {
                            cal_store.with_value(|cal| {
                                cal.as_ref().and_then(|c| c.micron_for_click_rounded(c_val))
                            })
                        });
                        calc_click_str.set(raw);
                        calc_exact_info.set(None);
                        calc_micron_str.set(micron.map(|m| m.to_string()).unwrap_or_default());
                    };
                    let step_click = move |delta_units: i64| {
                        update_from_click(step_decimal_value(
                            &calc_click_str.get_untracked(),
                            delta_units,
                            1,
                            0.0,
                            max_clicks,
                        ));
                    };

                    view! {
                        <h1 id="grinder-detail-title">{item.name.clone()}</h1>

                        <div class="metric-strip">
                            <span class="metric-chip">{item.kind.label_ko()}</span>
                            {max_clicks.map(|mc| view! {
                                <span class="metric-chip">{format!("최대 {}클릭", format_click(mc))}</span>
                            })}
                            {range_chip.map(|(lo, hi)| view! {
                                <span class="metric-chip positive">{format!("{lo} ~ {hi} µm")}</span>
                            })}
                        </div>

                        {item.memo.map(|m| view! {
                            <p class="card-meta" style="margin: 0;">{m}</p>
                        })}

                        <div class="sub-panel stack grinder-calc-panel">
                            <strong>"클릭 ↔ 마이크론 변환"</strong>
                            <div class="grinder-calc-grid">
                                <div class="field">
                                    <label for="grinder-calc-click">
                                        {match max_clicks {
                                            Some(mc) => format!("클릭 수 (0 ~ {})", format_click(mc)),
                                            None => "클릭 수".to_string(),
                                        }}
                                    </label>
                                    <div class="decimal-input-box">
                                        <input
                                            id="grinder-calc-click"
                                            class="decimal-input-field"
                                            type="text"
                                            inputmode="decimal"
                                            autocomplete="off"
                                            spellcheck="false"
                                            placeholder="예: 24.5"
                                            prop:value=move || calc_click_str.get()
                                            on:input=move |ev| {
                                                let raw = event_target_value(&ev);
                                                let cleaned = sanitize_decimal_input(&raw, 1);
                                                if cleaned != raw {
                                                    event_target::<web_sys::HtmlInputElement>(&ev).set_value(&cleaned);
                                                }
                                                update_from_click(cleaned);
                                            }
                                            on:keydown=move |ev| {
                                                match ev.key().as_str() {
                                                    "ArrowUp" => {
                                                        ev.prevent_default();
                                                        step_click(1);
                                                    }
                                                    "ArrowDown" => {
                                                        ev.prevent_default();
                                                        step_click(-1);
                                                    }
                                                    _ => {}
                                                }
                                            }
                                        />
                                        <div class="decimal-step-group" role="group" aria-label="클릭 수 조절 (±0.1)">
                                            <button
                                                type="button"
                                                class="decimal-step-btn"
                                                tabindex="-1"
                                                aria-label="0.1 감소"
                                                on:click=move |_| step_click(-1)
                                            >
                                                "−"
                                            </button>
                                            <button
                                                type="button"
                                                class="decimal-step-btn"
                                                tabindex="-1"
                                                aria-label="0.1 증가"
                                                on:click=move |_| step_click(1)
                                            >
                                                "+"
                                            </button>
                                        </div>
                                    </div>
                                    {max_clicks.map(|mc| view! {
                                        <input
                                            id="grinder-calc-slider"
                                            class="grinder-calc-slider"
                                            type="range"
                                            min="0"
                                            max=format_click(mc)
                                            step="0.1"
                                            aria-label="클릭 수 슬라이더"
                                            prop:value=move || {
                                                calc_click_str
                                                    .get()
                                                    .trim()
                                                    .parse::<f64>()
                                                    .map(|v| format_click(v.min(mc).max(0.0)))
                                                    .unwrap_or_else(|_| "0".to_string())
                                            }
                                            on:input=move |ev| {
                                                let val = event_target_value(&ev).parse::<f64>().unwrap_or(0.0);
                                                update_from_click(format_click(val.min(mc).max(0.0)));
                                            }
                                        />
                                    })}
                                </div>

                                <div class="field">
                                    <label for="grinder-calc-micron">"마이크론 (µm)"</label>
                                    <input
                                        id="grinder-calc-micron"
                                        type="number"
                                        autocomplete="off"
                                        min="0"
                                        step="1"
                                        disabled=!is_calculable
                                        placeholder=if is_calculable { "예: 700" } else { "캘리브레이션 필요" }
                                        prop:value=move || calc_micron_str.get()
                                        on:input=move |ev| {
                                            let raw = event_target_value(&ev);
                                            let matched = raw.trim().parse::<f64>().ok().and_then(|m_val| {
                                                cal_store.with_value(|cal| {
                                                    cal.as_ref().and_then(|c| c.click_for_micron(m_val))
                                                })
                                            });
                                            calc_micron_str.set(raw);
                                            if let Some(m) = matched {
                                                calc_click_str.set(format_click(m.nearest_click));
                                            }
                                            calc_exact_info.set(matched.map(|m| {
                                                (m.exact_click, m.nearest_click, m.nearest_click_micron, m.clamped)
                                            }));
                                        }
                                    />
                                </div>
                            </div>

                            {move || {
                                if !is_calculable {
                                    return Some(view! {
                                        <div class="grinder-calc-result">
                                            <span class="hint">"캘리브레이션이 설정되지 않았습니다. '수정'에서 기준점을 입력하세요."</span>
                                        </div>
                                    });
                                }
                                let clamped = calc_exact_info.get().is_some_and(|(_, _, _, clamped)| clamped);
                                clamped.then(|| view! {
                                    <div class="grinder-calc-result">
                                        <span class="hint-warn">"설정 가능 범위를 벗어나 최소/최대 클릭으로 조정되었습니다."</span>
                                    </div>
                                })
                            }}

                            {sorted_pts.map(|pts| view! {
                                <div class="metric-strip">
                                    {pts.into_iter().map(|p| view! {
                                        <span class="metric-chip">{format!("{}클릭 = {}µm", format_click(p.click), p.micron)}</span>
                                    }).collect_view()}
                                </div>
                            })}
                        </div>

                        <div class="dialog-actions">
                            <button
                                type="button"
                                class="btn btn-sm"
                                on:click=move |_| {
                                    close_grinder_detail();
                                    on_clear_notify.run(());
                                    populate_eq_form(edit_target.clone());
                                    show_form.set(true);
                                }
                            >
                                "수정"
                            </button>
                            <button
                                type="button"
                                class="btn btn-primary btn-sm"
                                on:click=move |_| close_grinder_detail()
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

#[component]
pub fn BeansView(
    api: RwSignal<ApiClient>,
    beans: RwSignal<Vec<Bean>>,
    roasteries: RwSignal<Vec<Roastery>>,
    user_prefs: RwSignal<UserPreferences>,
    prefs_loaded: RwSignal<bool>,
    on_reload: Callback<()>,
    on_notify: Callback<(String, bool)>,
    on_clear_notify: Callback<()>,
) -> impl IntoView {
    let bean_form_ref = NodeRef::<leptos::html::Form>::new();
    let show_form = RwSignal::new(false);
    let template_id = RwSignal::new(String::new());
    let initial_filter = user_prefs.get_untracked().bean_filter;
    let list_filter = RwSignal::new(BeanListFilter::from_str_opt(&initial_filter.list_filter));

    // Search & filter state (hydrated & persisted via SQLite user_preferences)
    let search_field = RwSignal::new(BeanSearchField::from_str_opt(&initial_filter.search_field));
    let search_q = RwSignal::new(initial_filter.search_q);
    let filter_roast = RwSignal::new(initial_filter.filter_roast);
    let filter_type = RwSignal::new(initial_filter.filter_type);
    let filter_roast_from = RwSignal::new(initial_filter.filter_roast_from);
    let filter_roast_to = RwSignal::new(initial_filter.filter_roast_to);
    let sort_by = RwSignal::new(initial_filter.sort_by);
    let custom_order = RwSignal::new(initial_filter.custom_order);
    let filter_hydrated = RwSignal::new(prefs_loaded.get_untracked());

    // Hydrate filters once server/app preferences finish loading
    Effect::new(move |_| {
        if prefs_loaded.get() && !filter_hydrated.get_untracked() {
            let f = user_prefs.get_untracked().bean_filter;
            let _ = list_filter.try_set(BeanListFilter::from_str_opt(&f.list_filter));
            let _ = search_field.try_set(BeanSearchField::from_str_opt(&f.search_field));
            let _ = search_q.try_set(f.search_q);
            let _ = filter_roast.try_set(f.filter_roast);
            let _ = filter_type.try_set(f.filter_type);
            let _ = filter_roast_from.try_set(f.filter_roast_from);
            let _ = filter_roast_to.try_set(f.filter_roast_to);
            let _ = sort_by.try_set(f.sort_by);
            let _ = custom_order.try_set(f.custom_order);
            let _ = filter_hydrated.try_set(true);
        }
    });

    // Persist filter changes across app & server restarts
    Effect::new(move |_| {
        let next_filter = BeanFilterState {
            list_filter: list_filter.get().as_str().to_string(),
            search_field: search_field.get().as_str().to_string(),
            search_q: search_q.get(),
            filter_roast: filter_roast.get(),
            filter_type: filter_type.get(),
            filter_roast_from: filter_roast_from.get(),
            filter_roast_to: filter_roast_to.get(),
            sort_by: sort_by.get(),
            custom_order: custom_order.get(),
        };
        if !filter_hydrated.get_untracked() {
            return;
        }
        let mut prefs = user_prefs.get_untracked();
        if prefs.bean_filter == next_filter {
            return;
        }
        prefs.bean_filter = next_filter;
        let _ = user_prefs.try_set(prefs.clone());
        let client = api.get_untracked();
        leptos::task::spawn_local(async move {
            let _ = client.save_user_preferences(&prefs).await;
        });
    });

    let active_field_category = RwSignal::new(Option::<BeanFieldCategory>::None);

    let reset_field_category = move || {
        let Some(cat) = active_field_category.get_untracked() else {
            return;
        };
        let mut prefs = user_prefs.get_untracked();
        match cat {
            BeanFieldCategory::Crop => prefs.bean_fields.reset_crop_info(),
            BeanFieldCategory::Roast => prefs.bean_fields.reset_roast_info(),
            BeanFieldCategory::Quality => prefs.bean_fields.reset_qualities(),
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

    let update_field_cfg = move |mutate: fn(&mut BeanFieldConfig, bool), val: bool| {
        let mut prefs = user_prefs.get_untracked();
        mutate(&mut prefs.bean_fields, val);
        let _ = user_prefs.try_set(prefs.clone());
        let client = api.get_untracked();
        leptos::task::spawn_local(async move {
            if let Err(err) = client.save_user_preferences(&prefs).await {
                on_notify.run((format!("필드 설정 저장 실패: {err}"), true));
            }
        });
    };

    let show_archive = Memo::new(move |_| user_prefs.get().bean_archive_numbering);

    let set_archive_numbering = move |enabled: bool| {
        let mut prefs = user_prefs.get_untracked();
        prefs.bean_archive_numbering = enabled;
        let _ = user_prefs.try_set(prefs.clone());
        let client = api.get_untracked();
        leptos::task::spawn_local(async move {
            if let Err(err) = client.save_user_preferences(&prefs).await {
                let _ = user_prefs.try_update(|p| p.bean_archive_numbering = !enabled);
                on_notify.run((format!("번호 아카이빙 설정 저장 실패: {err}"), true));
            }
        });
    };

    // Form state
    let editing_id = RwSignal::new(Option::<Uuid>::None);
    let name = RwSignal::new(String::new());
    let bean_type = RwSignal::new(BeanType::Single);
    let blend_rows = RwSignal::new(Vec::<BlendRowDraft>::new());
    let next_blend_key = RwSignal::new(1u64);
    let roastery = RwSignal::new(String::new());
    let roast_date = RwSignal::new(String::new());
    let recommended_degassing_date = RwSignal::new(String::new());
    let roast_level = RwSignal::new(String::new());
    let flavor_notes = RwSignal::new(String::new());
    let memo = RwSignal::new(String::new());
    let acidity = RwSignal::new(Option::<f64>::None);
    let body = RwSignal::new(Option::<f64>::None);
    let fermentation = RwSignal::new(Option::<f64>::None);
    let is_archived = RwSignal::new(false);
    let image_data_url = RwSignal::new(Option::<String>::None);
    let purchase_url = RwSignal::new(String::new());
    let region = RwSignal::new(String::new());
    let farm = RwSignal::new(String::new());
    let washing_station = RwSignal::new(String::new());
    let producer = RwSignal::new(String::new());
    let altitude = RwSignal::new(String::new());
    // v0.3.0 Crop Info / Roast Info / Bean Qualities signals
    let country = RwSignal::new(String::new());
    let variety = RwSignal::new(String::new());
    let process = RwSignal::new(String::new());
    let crop_lot_id = RwSignal::new(String::new());
    let crop_year = RwSignal::new(String::new());
    let harvest_date = RwSignal::new(String::new());
    let roaster_type = RwSignal::new(String::new());
    let roast_lot_id = RwSignal::new(String::new());
    let roast_duration = RwSignal::new(String::new());
    let roast_color = RwSignal::new(String::new());
    let moisture = RwSignal::new(String::new());
    let bulk_density = RwSignal::new(String::new());
    let true_density = RwSignal::new(String::new());
    let avg_bean_diameter = RwSignal::new(String::new());
    let screen_size = RwSignal::new(String::new());
    let size_grade = RwSignal::new(String::new());
    let saving = RwSignal::new(false);

    // Detail, field editor & full-size image lightbox dialog state
    let detail_bean = RwSignal::new(Option::<Bean>::None);
    let detail_dialog_ref = NodeRef::<leptos::html::Dialog>::new();
    let field_editor_dialog_ref = NodeRef::<leptos::html::Dialog>::new();
    let lightbox_img = RwSignal::new(Option::<(String, String)>::None);
    let lightbox_dialog_ref = NodeRef::<leptos::html::Dialog>::new();

    let open_field_editor = move |cat: BeanFieldCategory| {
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

    let (confirm_open, set_confirm_open) = signal(false);
    let (confirm_title, set_confirm_title) = signal(String::new());
    let (confirm_message, set_confirm_message) = signal(String::new());
    let delete_target = RwSignal::new(Option::<Uuid>::None);

    let reset_form = move || {
        editing_id.set(None);
        template_id.set(String::new());
        name.set(String::new());
        bean_type.set(BeanType::Single);
        blend_rows.set(Vec::new());
        next_blend_key.set(1);
        roastery.set(String::new());
        roast_date.set(String::new());
        recommended_degassing_date.set(String::new());
        roast_level.set(String::new());
        flavor_notes.set(String::new());
        memo.set(String::new());
        acidity.set(None);
        body.set(None);
        fermentation.set(None);
        is_archived.set(false);
        image_data_url.set(None);
        purchase_url.set(String::new());
        region.set(String::new());
        farm.set(String::new());
        washing_station.set(String::new());
        producer.set(String::new());
        altitude.set(String::new());
        country.set(String::new());
        variety.set(String::new());
        process.set(String::new());
        crop_lot_id.set(String::new());
        crop_year.set(String::new());
        harvest_date.set(String::new());
        roaster_type.set(String::new());
        roast_lot_id.set(String::new());
        roast_duration.set(String::new());
        roast_color.set(String::new());
        moisture.set(String::new());
        bulk_density.set(String::new());
        true_density.set(String::new());
        avg_bean_diameter.set(String::new());
        screen_size.set(String::new());
        size_grade.set(String::new());
        #[cfg(target_arch = "wasm32")]
        if let Some(form) = bean_form_ref.get_untracked() {
            form.reset();
        }
    };

    let add_blend_row = move |_| {
        let key = next_blend_key.get_untracked();
        next_blend_key.set(key + 1);
        blend_rows.update(|list| {
            list.push(BlendRowDraft {
                key,
                origin_name: String::new(),
                percentage: String::new(),
            });
        });
    };

    let blend_sum = Memo::new(move |_| {
        blend_rows
            .get()
            .iter()
            .map(|r| r.percentage.trim().parse::<f64>().unwrap_or(0.0))
            .sum::<f64>()
    });

    let open_detail = move |bean: Bean| {
        detail_bean.set(Some(bean));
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
        detail_bean.set(None);
    };

    let open_lightbox = move |src: String, alt: String| {
        lightbox_img.set(Some((src, alt)));
        if let Some(el) = lightbox_dialog_ref.get() {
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

    let close_lightbox = move || {
        if let Some(el) = lightbox_dialog_ref.get() {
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
        lightbox_img.set(None);
    };

    let handle_submit = move |ev: leptos::ev::SubmitEvent| {
        ev.prevent_default();
        if saving.get_untracked() {
            return;
        }
        let name_val = name.get_untracked();
        if name_val.trim().is_empty() {
            on_notify.run(("제품 이름을 입력해 주세요.".to_string(), true));
            return;
        }

        let b_type = bean_type.get_untracked();
        let mut parsed_components = Vec::new();
        if b_type == BeanType::Blend {
            let rows = blend_rows.get_untracked();
            if !rows.is_empty() {
                let mut total = 0.0;
                for (i, row) in rows.into_iter().enumerate() {
                    if row.origin_name.trim().is_empty() {
                        on_notify
                            .run((format!("{}번 블렌드 원두명을 입력해 주세요.", i + 1), true));
                        return;
                    }
                    let pct = match row.percentage.trim().parse::<f64>() {
                        Ok(v) if v.is_finite() && v > 0.0 => v,
                        _ => {
                            on_notify.run((
                                format!("{}번 블렌드 비율(%)은 0보다 큰 숫자여야 합니다.", i + 1),
                                true,
                            ));
                            return;
                        }
                    };
                    total += pct;
                    parsed_components.push(BlendComponent {
                        origin_name: row.origin_name.trim().to_string(),
                        percentage: pct,
                    });
                }
                if (total - 100.0).abs() > 0.01 {
                    on_notify.run((
                        format!("블렌드 비율의 총합은 100%여야 합니다. (현재 {total:.1}%)"),
                        true,
                    ));
                    return;
                }
            }
        }

        let req_roastery = non_empty(roastery.get_untracked());
        let req_roast_date = non_empty(roast_date.get_untracked());
        let req_degas_date = non_empty(recommended_degassing_date.get_untracked());
        let req_level = roast_level
            .get_untracked()
            .trim()
            .parse::<RoastLevel>()
            .ok();
        let req_flavor = non_empty(flavor_notes.get_untracked());
        let req_memo = non_empty(memo.get_untracked());
        let req_acidity = acidity.get_untracked();
        let req_body = body.get_untracked();
        let req_fermentation = fermentation.get_untracked();
        let req_archived = is_archived.get_untracked();
        let req_image = image_data_url.get_untracked().and_then(non_empty);
        let req_url = non_empty(purchase_url.get_untracked());
        let req_region = non_empty(region.get_untracked());
        let req_farm = non_empty(farm.get_untracked());
        let req_station = non_empty(washing_station.get_untracked());
        let req_producer = non_empty(producer.get_untracked());
        let req_altitude = non_empty(altitude.get_untracked());
        let req_country = non_empty(country.get_untracked());
        let req_variety = non_empty(variety.get_untracked());
        let req_process = non_empty(process.get_untracked());
        let req_crop_lot = non_empty(crop_lot_id.get_untracked());
        let req_crop_year = non_empty(crop_year.get_untracked());
        let req_harvest_date = non_empty(harvest_date.get_untracked());
        let req_roaster_type = non_empty(roaster_type.get_untracked());
        let req_roast_lot = non_empty(roast_lot_id.get_untracked());
        let req_roast_duration = non_empty(roast_duration.get_untracked());
        let req_roast_color = non_empty(roast_color.get_untracked());
        let req_moisture = non_empty(moisture.get_untracked());
        let req_bulk_density = non_empty(bulk_density.get_untracked());
        let req_true_density = non_empty(true_density.get_untracked());
        let req_avg_dia = non_empty(avg_bean_diameter.get_untracked());
        let req_screen = non_empty(screen_size.get_untracked());
        let req_size_grade = non_empty(size_grade.get_untracked());
        let target = editing_id.get_untracked();
        let client = api.get_untracked();

        saving.set(true);
        leptos::task::spawn_local(async move {
            let res = match target {
                None => client
                    .create_bean(&CreateBeanRequest {
                        name: name_val,
                        bean_type: b_type,
                        blend_components: parsed_components,
                        roastery: req_roastery,
                        roast_date: req_roast_date,
                        roast_level: req_level,
                        flavor_notes: req_flavor,
                        memo: req_memo,
                        acidity: req_acidity,
                        body: req_body,
                        fermentation: req_fermentation,
                        recommended_degassing_date: req_degas_date,
                        is_archived: req_archived,
                        image_data_url: req_image,
                        purchase_url: req_url,
                        region: req_region,
                        farm: req_farm,
                        washing_station: req_station,
                        producer: req_producer,
                        altitude: req_altitude,
                        country: req_country,
                        variety: req_variety,
                        process: req_process,
                        crop_lot_id: req_crop_lot,
                        crop_year: req_crop_year,
                        harvest_date: req_harvest_date,
                        roaster_type: req_roaster_type,
                        roast_lot_id: req_roast_lot,
                        roast_duration: req_roast_duration,
                        roast_color: req_roast_color,
                        moisture: req_moisture,
                        bulk_density: req_bulk_density,
                        true_density: req_true_density,
                        avg_bean_diameter: req_avg_dia,
                        screen_size: req_screen,
                        size_grade: req_size_grade,
                    })
                    .await
                    .map(|_| "원두를 등록했습니다."),
                Some(id) => client
                    .update_bean(
                        id,
                        &UpdateBeanRequest {
                            name: name_val,
                            bean_type: b_type,
                            blend_components: parsed_components,
                            roastery: req_roastery,
                            roast_date: req_roast_date,
                            roast_level: req_level,
                            flavor_notes: req_flavor,
                            memo: req_memo,
                            acidity: req_acidity,
                            body: req_body,
                            fermentation: req_fermentation,
                            recommended_degassing_date: req_degas_date,
                            is_archived: req_archived,
                            image_data_url: req_image,
                            purchase_url: req_url,
                            region: req_region,
                            farm: req_farm,
                            washing_station: req_station,
                            producer: req_producer,
                            altitude: req_altitude,
                            country: req_country,
                            variety: req_variety,
                            process: req_process,
                            crop_lot_id: req_crop_lot,
                            crop_year: req_crop_year,
                            harvest_date: req_harvest_date,
                            roaster_type: req_roaster_type,
                            roast_lot_id: req_roast_lot,
                            roast_duration: req_roast_duration,
                            roast_color: req_roast_color,
                            moisture: req_moisture,
                            bulk_density: req_bulk_density,
                            true_density: req_true_density,
                            avg_bean_diameter: req_avg_dia,
                            screen_size: req_screen,
                            size_grade: req_size_grade,
                        },
                    )
                    .await
                    .map(|_| "원두 정보를 수정했습니다."),
            };
            saving.set(false);
            match res {
                Ok(msg) => {
                    reset_form();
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
                match client.delete_bean(id).await {
                    Ok(()) => {
                        on_notify.run(("원두를 삭제했습니다.".to_string(), false));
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

    let handle_paste = move |clip: web_sys::ClipboardEvent| {
        #[cfg(target_arch = "wasm32")]
        {
            if let Some(data) = clip.clipboard_data() {
                let items = data.items();
                for i in 0..items.length() {
                    if let Some(item) = items.get(i) {
                        let mime = item.type_();
                        if mime.starts_with("image/")
                            && let Ok(Some(file)) = item.get_as_file()
                        {
                            clip.prevent_default();
                            read_image_file(file, image_data_url, on_notify);
                            return;
                        }
                    }
                }
            }
        }
        #[cfg(not(target_arch = "wasm32"))]
        let _ = clip;
    };

    let handle_file_pick = move |ev: leptos::ev::Event| {
        #[cfg(target_arch = "wasm32")]
        {
            use wasm_bindgen::JsCast;
            if let Some(target) = ev.target()
                && let Ok(input) = target.dyn_into::<web_sys::HtmlInputElement>()
                && let Some(files) = input.files()
                && let Some(file) = files.get(0)
            {
                read_image_file(file, image_data_url, on_notify);
            }
        }
        #[cfg(not(target_arch = "wasm32"))]
        let _ = ev;
    };

    let has_bean_filters = Memo::new(move |_| {
        !search_q.get().trim().is_empty()
            || !filter_roast.get().is_empty()
            || !filter_type.get().is_empty()
            || !filter_roast_from.get().is_empty()
            || !filter_roast_to.get().is_empty()
            || sort_by.get() != BeanSortBy::default()
            || search_field.get() != BeanSearchField::All
    });

    let filtered_beans = Memo::new(move |_| {
        let f = list_filter.get();
        let field = search_field.get();
        let q = search_q.get().trim().to_lowercase();
        let q_number = parse_archive_number_query(&q);
        let roast_opt = filter_roast.get().trim().parse::<RoastLevel>().ok();
        let type_opt = filter_type.get().trim().parse::<BeanType>().ok();
        let r_from = filter_roast_from.get();
        let r_to = filter_roast_to.get();
        let sort = sort_by.get();
        let order = custom_order.get();

        let mut list: Vec<Bean> = beans
            .get()
            .into_iter()
            .filter(|b| match f {
                BeanListFilter::Active => !b.is_archived,
                BeanListFilter::Archived => b.is_archived,
                BeanListFilter::All => true,
            })
            .filter(|b| {
                if let Some(rl) = roast_opt
                    && b.roast_level != Some(rl)
                {
                    return false;
                }
                if let Some(bt) = type_opt
                    && b.bean_type != bt
                {
                    return false;
                }
                if !r_from.is_empty() {
                    match b.roast_date.as_deref() {
                        Some(d) if d >= r_from.as_str() => {}
                        _ => return false,
                    }
                }
                if !r_to.is_empty() {
                    match b.roast_date.as_deref() {
                        Some(d) if d <= r_to.as_str() => {}
                        _ => return false,
                    }
                }
                if !q.is_empty() {
                    let number_matched = q_number.is_some() && b.archive_number == q_number;
                    let matched = match field {
                        BeanSearchField::Name => {
                            number_matched || b.name.to_lowercase().contains(&q)
                        }
                        BeanSearchField::Roastery => b
                            .roastery
                            .as_deref()
                            .unwrap_or("")
                            .to_lowercase()
                            .contains(&q),
                        BeanSearchField::Flavor => b
                            .flavor_notes
                            .as_deref()
                            .unwrap_or("")
                            .to_lowercase()
                            .contains(&q),
                        BeanSearchField::All => {
                            let blend_names = b
                                .blend_components
                                .iter()
                                .map(|c| c.origin_name.as_str())
                                .collect::<Vec<_>>()
                                .join(" ");
                            let hay = [
                                b.name.as_str(),
                                b.roastery.as_deref().unwrap_or(""),
                                b.flavor_notes.as_deref().unwrap_or(""),
                                b.memo.as_deref().unwrap_or(""),
                                blend_names.as_str(),
                            ]
                            .join(" ")
                            .to_lowercase();
                            number_matched || hay.contains(&q)
                        }
                    };
                    if !matched {
                        return false;
                    }
                }
                true
            })
            .collect();
        sort_beans(&mut list, sort, &order);
        list
    });

    let counts = Memo::new(move |_| {
        let all = beans.get();
        let active = all.iter().filter(|b| !b.is_archived).count();
        let archived = all.len() - active;
        (active, archived, all.len())
    });

    let fill_from_bean = move |src: Bean, keep_archived: bool| {
        name.set(src.name);
        bean_type.set(src.bean_type);
        let rows: Vec<BlendRowDraft> = src
            .blend_components
            .iter()
            .enumerate()
            .map(|(i, c)| BlendRowDraft {
                key: i as u64 + 1,
                origin_name: c.origin_name.clone(),
                percentage: format_half_score(c.percentage),
            })
            .collect();
        next_blend_key.set(rows.len() as u64 + 1);
        blend_rows.set(rows);
        roastery.set(src.roastery.unwrap_or_default());
        roast_date.set(src.roast_date.unwrap_or_default());
        recommended_degassing_date.set(src.recommended_degassing_date.unwrap_or_default());
        roast_level.set(
            src.roast_level
                .map(|r| r.as_str().to_string())
                .unwrap_or_default(),
        );
        flavor_notes.set(src.flavor_notes.unwrap_or_default());
        memo.set(src.memo.unwrap_or_default());
        acidity.set(src.acidity);
        body.set(src.body);
        fermentation.set(src.fermentation);
        is_archived.set(keep_archived && src.is_archived);
        image_data_url.set(src.image_data_url);
        purchase_url.set(src.purchase_url.unwrap_or_default());
        region.set(src.region.unwrap_or_default());
        farm.set(src.farm.unwrap_or_default());
        washing_station.set(src.washing_station.unwrap_or_default());
        producer.set(src.producer.unwrap_or_default());
        altitude.set(src.altitude.unwrap_or_default());
        country.set(src.country.unwrap_or_default());
        variety.set(src.variety.unwrap_or_default());
        process.set(src.process.unwrap_or_default());
        crop_lot_id.set(src.crop_lot_id.unwrap_or_default());
        crop_year.set(src.crop_year.unwrap_or_default());
        harvest_date.set(src.harvest_date.unwrap_or_default());
        roaster_type.set(src.roaster_type.unwrap_or_default());
        roast_lot_id.set(src.roast_lot_id.unwrap_or_default());
        roast_duration.set(src.roast_duration.unwrap_or_default());
        roast_color.set(src.roast_color.unwrap_or_default());
        moisture.set(src.moisture.unwrap_or_default());
        bulk_density.set(src.bulk_density.unwrap_or_default());
        true_density.set(src.true_density.unwrap_or_default());
        avg_bean_diameter.set(src.avg_bean_diameter.unwrap_or_default());
        screen_size.set(src.screen_size.unwrap_or_default());
        size_grade.set(src.size_grade.unwrap_or_default());
    };

    let open_create_bean = move |_| {
        on_clear_notify.run(());
        reset_form();
        show_form.set(true);
    };

    let close_editor_bean = move |_| {
        on_clear_notify.run(());
        reset_form();
        show_form.set(false);
    };

    view! {
        <section class="stack">
            <Show
                when=move || show_form.get()
                fallback=move || view! {
                    <div class="page-header">
                        <div>
                            <h1>"원두 관리"</h1>
                        </div>
                        <button type="button" class="btn btn-primary" on:click=open_create_bean>
                            "+ 원두 추가"
                        </button>
                    </div>

                    // Clean 2-tier Bean Search & Filter panel
                    <search>
                        <div class="card filter-panel stack" style="gap: 0.85rem;">
                            <div class="search-row">
                                <div class="field search-field-select">
                                    <label for="bean-search-field">"검색 항목"</label>
                                    <select
                                        id="bean-search-field"
                                        prop:value=move || match search_field.get() {
                                            BeanSearchField::All => "all",
                                            BeanSearchField::Name => "name",
                                            BeanSearchField::Roastery => "roastery",
                                            BeanSearchField::Flavor => "flavor",
                                        }
                                        on:change=move |ev| search_field.set(BeanSearchField::from_str_opt(&event_target_value(&ev)))
                                    >
                                        <option value="all" prop:selected=move || search_field.get() == BeanSearchField::All>"통합 검색"</option>
                                        <option value="name" prop:selected=move || search_field.get() == BeanSearchField::Name>"제품 이름"</option>
                                        <option value="roastery" prop:selected=move || search_field.get() == BeanSearchField::Roastery>"로스팅 업체"</option>
                                        <option value="flavor" prop:selected=move || search_field.get() == BeanSearchField::Flavor>"향미"</option>
                                    </select>
                                </div>
                                <div class="field grow">
                                    <label for="bean-search-q">"검색어"</label>
                                    <input
                                        id="bean-search-q"
                                        type="search"
                                        autocomplete="off"
                                        placeholder="제품 이름, #번호, 로스팅 업체, 향미로 검색..."
                                        prop:value=move || search_q.get()
                                        on:input=move |ev| search_q.set(event_target_value(&ev))
                                    />
                                </div>
                                <Show when=move || has_bean_filters.get()>
                                    <button
                                        type="button"
                                        class="btn btn-sm"
                                        on:click=move |_| {
                                            search_field.set(BeanSearchField::All);
                                            search_q.set(String::new());
                                            filter_roast.set(String::new());
                                            filter_type.set(String::new());
                                            filter_roast_from.set(String::new());
                                            filter_roast_to.set(String::new());
                                            sort_by.set(BeanSortBy::default());
                                        }
                                    >
                                        "필터 초기화"
                                    </button>
                                </Show>
                            </div>

                            <div class="form-grid-3">
                                <div class="field">
                                    <label for="bean-filter-roast">"배전도"</label>
                                    <select
                                        id="bean-filter-roast"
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
                                    <label for="bean-filter-type">"원두 구분"</label>
                                    <select
                                        id="bean-filter-type"
                                        prop:value=move || filter_type.get()
                                        on:change=move |ev| filter_type.set(event_target_value(&ev))
                                    >
                                        <option value="" prop:selected=move || filter_type.get().is_empty()>"전체"</option>
                                        {BeanType::all()
                                            .into_iter()
                                            .map(|bt| view! {
                                                <option value=bt.as_str() prop:selected=move || filter_type.get() == bt.as_str()>
                                                    {bt.label_ko()}
                                                </option>
                                            })
                                            .collect_view()}
                                    </select>
                                </div>
                                <div class="field">
                                    <label for="bean-sort-by">"정렬 기준"</label>
                                    <select
                                        id="bean-sort-by"
                                        prop:value=move || sort_by.get().as_str()
                                        on:change=move |ev| sort_by.set(BeanSortBy::from_str_opt(&event_target_value(&ev)))
                                    >
                                        {BeanSortBy::all()
                                            .into_iter()
                                            .map(|sb| view! {
                                                <option value=sb.as_str() prop:selected=move || sort_by.get() == sb>
                                                    {sb.label_ko()}
                                                </option>
                                            })
                                            .collect_view()}
                                    </select>
                                </div>
                                <div class="field field-full">
                                    <label for="bean-filter-roast-from">"로스팅 날짜 (기간)"</label>
                                    <div class="date-range-pair">
                                        <DateInput id="bean-filter-roast-from" value=filter_roast_from aria_label="로스팅 시작일" />
                                        <span class="time-sep" aria-hidden="true">"~"</span>
                                        <DateInput id="bean-filter-roast-to" value=filter_roast_to aria_label="로스팅 종료일" />
                                    </div>
                                </div>
                            </div>
                        </div>
                    </search>

                    <div class="row-between">
                        <div class="row">
                            <button
                                type="button"
                                class=move || if list_filter.get() == BeanListFilter::Active { "chip-btn active" } else { "chip-btn" }
                                on:click=move |_| list_filter.set(BeanListFilter::Active)
                            >
                                {move || format!("보유 중 ({})", counts.get().0)}
                            </button>
                            <button
                                type="button"
                                class=move || if list_filter.get() == BeanListFilter::Archived { "chip-btn active" } else { "chip-btn" }
                                on:click=move |_| list_filter.set(BeanListFilter::Archived)
                            >
                                {move || format!("원두 소진 ({})", counts.get().1)}
                            </button>
                            <button
                                type="button"
                                class=move || if list_filter.get() == BeanListFilter::All { "chip-btn active" } else { "chip-btn" }
                                on:click=move |_| list_filter.set(BeanListFilter::All)
                            >
                                {move || format!("전체 ({})", counts.get().2)}
                            </button>
                        </div>
                        <div class="label-with-tip">
                            <label class="checkbox-inline" for="bean-archive-numbering">
                                <input
                                    id="bean-archive-numbering"
                                    type="checkbox"
                                    class="checkbox-custom"
                                    prop:checked=move || show_archive.get()
                                    on:change=move |ev| set_archive_numbering(event_target_checked(&ev))
                                />
                                <span>"번호 아카이빙"</span>
                            </label>
                            <InfoTip id="tip-bean-archive-numbering" label="번호 아카이빙 설명" text="원두 등록 시 #1, #2... 자동 부여 (삭제 시 번호 미재사용)" />
                        </div>
                    </div>

                    <Show when=move || sort_by.get() == BeanSortBy::Custom>
                        <div class="custom-sort-banner">
                            "사용자 지정 정렬 중 · 각 카드의 ↑/↓ 버튼으로 순서를 변경할 수 있습니다."
                        </div>
                    </Show>

                    {move || {
                        let items = filtered_beans.get();
                        let is_custom = sort_by.get() == BeanSortBy::Custom;
                        let visible_ids: Vec<Uuid> = items.iter().map(|b| b.id).collect();
                        let total_visible = items.len();
                        let today = today_local_date();
                        let show_number = show_archive.get();
                        if items.is_empty() {
                            view! {
                                <div class="empty-state">
                                    <p>{if has_bean_filters.get() {
                                        "검색/필터 조건에 일치하는 원두가 없습니다."
                                    } else {
                                        match list_filter.get() {
                                            BeanListFilter::Active => "보유 중인 원두가 없습니다. '+ 원두 추가'를 눌러 등록해 보세요.",
                                            BeanListFilter::Archived => "소진된 원두가 없습니다.",
                                            BeanListFilter::All => "등록된 원두가 없습니다.",
                                        }
                                    }}</p>
                                </div>
                            }.into_any()
                        } else {
                            view! {
                                <div class="card-grid">
                                    {items
                                        .into_iter()
                                        .enumerate()
                                        .map(|(idx, bean)| {
                                            let detail_target = bean.clone();
                                            let dup_bean = bean.clone();
                                            let edit_bean = bean.clone();
                                            let toggle_bean = bean.clone();
                                            let del_id = bean.id;
                                            let bean_id = bean.id;
                                            let vis_up = visible_ids.clone();
                                            let vis_down = visible_ids.clone();
                                            let is_first = idx == 0;
                                            let is_last = idx + 1 >= total_visible;
                                            let del_name = bean.name.clone();
                                            let title = bean.display_name(show_number);
                                            let archive_chk_id = format!("bean-done-{}", bean.id);
                                            let elapsed_label = bean.days_since_roast(today).map(format_roast_elapsed);
                                            let degas_label = bean.days_until_degassing(today).map(format_degassing_status);
                                            view! {
                                                <article class=if bean.is_archived { "card stack bean-card-archived" } else { "card stack" } style="gap: 0.65rem;">
                                                    <div class="row-between">
                                                        <h3 class="card-title">{title}</h3>
                                                        <div class="row" style="gap: 0.35rem;">
                                                            {is_custom.then(|| view! {
                                                                <span class="reorder-btn-group">
                                                                    <button
                                                                        type="button"
                                                                        class="btn btn-sm reorder-btn"
                                                                        aria-label="위로 이동"
                                                                        disabled=is_first
                                                                        on:click=move |_| {
                                                                            let next = reorder_custom_ids(&vis_up, &custom_order.get_untracked(), bean_id, true);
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
                                                                            let next = reorder_custom_ids(&vis_down, &custom_order.get_untracked(), bean_id, false);
                                                                            custom_order.set(next);
                                                                        }
                                                                    >
                                                                        "↓"
                                                                    </button>
                                                                </span>
                                                            })}
                                                            {(bean.bean_type == BeanType::Blend).then(|| view! {
                                                                <span class="metric-chip positive">"블렌드"</span>
                                                            })}
                                                            {bean.is_archived.then(|| view! {
                                                                <span class="metric-chip warn">"원두 소진"</span>
                                                            })}
                                                        </div>
                                                    </div>
                                                    <div class="metric-strip">
                                                        {bean.roastery.map(|r| view! { <span class="metric-chip">{r}</span> })}
                                                        {bean.roast_date.map(|d| view! { <span class="metric-chip">{format!("로스팅 {d}")}</span> })}
                                                        {elapsed_label.map(|el| view! { <span class="metric-chip positive">{el}</span> })}
                                                        {bean.roast_level.map(|rl| view! { <span class="metric-chip">{rl.label_ko()}</span> })}
                                                        {bean.recommended_degassing_date.zip(degas_label).map(|(dd, dl)| view! {
                                                            <span class="metric-chip warn">{format!("{dl} ({dd})")}</span>
                                                        })}
                                                    </div>
                                                    {bean.flavor_notes.map(|fl| view! {
                                                        <p class="card-meta" style="margin: 0;"><strong>"향미: "</strong>{fl}</p>
                                                    })}

                                                    <label class="checkbox-inline" for=archive_chk_id.clone() style="margin-block-start: auto;">
                                                        <input
                                                            id=archive_chk_id.clone()
                                                            type="checkbox"
                                                            class="checkbox-custom"
                                                            prop:checked=bean.is_archived
                                                            on:change=move |ev| {
                                                                let checked = event_target_checked(&ev);
                                                                let client = api.get_untracked();
                                                                let id = toggle_bean.id;
                                                                let req = toggle_bean.to_update_request(checked);
                                                                leptos::task::spawn_local(async move {
                                                                    match client.update_bean(id, &req).await {
                                                                        Ok(_) => {
                                                                            let msg = if checked {
                                                                                "원두 소진 처리(아카이빙)했습니다."
                                                                            } else {
                                                                                "원두를 보유 중으로 복원했습니다."
                                                                            };
                                                                            on_notify.run((msg.to_string(), false));
                                                                            on_reload.run(());
                                                                        }
                                                                        Err(err) => on_notify.run((err, true)),
                                                                    }
                                                                });
                                                            }
                                                        />
                                                        <span>"원두 소진 (아카이빙)"</span>
                                                    </label>

                                                    <div class="row">
                                                        <button
                                                            type="button"
                                                            class="btn btn-primary btn-sm"
                                                            on:click=move |_| open_detail(detail_target.clone())
                                                        >
                                                            "자세히 보기"
                                                        </button>
                                                        <button
                                                            type="button"
                                                            class="btn btn-sm"
                                                            on:click=move |_| {
                                                                on_clear_notify.run(());
                                                                editing_id.set(None);
                                                                template_id.set(dup_bean.id.to_string());
                                                                fill_from_bean(dup_bean.clone(), false);
                                                                show_form.set(true);
                                                                on_notify.run(("원두 내용을 불러왔습니다. 수정할 부분만 변경해 등록하세요.".to_string(), false));
                                                            }
                                                        >
                                                            "복제"
                                                        </button>
                                                        <button
                                                            type="button"
                                                            class="btn btn-sm"
                                                            on:click=move |_| {
                                                                on_clear_notify.run(());
                                                                editing_id.set(Some(edit_bean.id));
                                                                template_id.set(String::new());
                                                                fill_from_bean(edit_bean.clone(), true);
                                                                show_form.set(true);
                                                            }
                                                        >
                                                            "수정"
                                                        </button>
                                                        <button
                                                            type="button"
                                                            class="btn btn-sm btn-danger"
                                                            on:click=move |_| {
                                                                delete_target.set(Some(del_id));
                                                                set_confirm_title.set("원두 삭제".to_string());
                                                                set_confirm_message.set(format!("'{del_name}' 원두를 삭제하시겠습니까?"));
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
                            }.into_any()
                        }
                    }}
                }
            >
                <div class="editor-header">
                    <div>
                        <h1>{move || if editing_id.get().is_some() { "원두 수정" } else { "새 원두 추가" }}</h1>
                    </div>
                    <button type="button" class="btn" on:click=close_editor_bean>
                        "← 목록으로"
                    </button>
                </div>

                <form node_ref=bean_form_ref class="card stack" autocomplete="off" on:submit=handle_submit>
                    <Show when=move || editing_id.get().is_none() && !beans.get().is_empty()>
                        <div class="template-bar">
                            <div class="field grow">
                                <label for="bean-template-select">"기존 원두 불러오기 (템플릿)"</label>
                                <select
                                    id="bean-template-select"
                                    prop:value=move || template_id.get()
                                    on:change=move |ev| template_id.set(event_target_value(&ev))
                                >
                                    <option value="">"불러올 원두 선택..."</option>
                                    {move || beans.get().into_iter().map(|b| {
                                        let id_s = b.id.to_string();
                                        let label = match b.roastery.as_deref() {
                                            Some(r) => format!("{} ({r})", b.name),
                                            None => b.name.clone(),
                                        };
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
                                        on_notify.run(("불러올 원두를 먼저 선택해 주세요.".to_string(), true));
                                        return;
                                    };
                                    if let Some(found) = beans.get_untracked().into_iter().find(|b| b.id == tid) {
                                        editing_id.set(None);
                                        fill_from_bean(found, false);
                                        on_notify.run(("원두 내용을 불러왔습니다. 수정할 부분만 변경해 등록하세요.".to_string(), false));
                                    }
                                }
                            >
                                "불러오기"
                            </button>
                        </div>
                    </Show>

                    <div class="form-grid-2">
                        <div class="field">
                            <label for="bean-name">"제품 이름 *"</label>
                            <input
                                id="bean-name"
                                type="text"
                                autocomplete="off"
                                required
                                placeholder="예: 에티오피아 예가체프 워카 / 하우스 블렌드"
                                prop:value=move || name.get()
                                on:input=move |ev| name.set(event_target_value(&ev))
                            />
                        </div>
                    <div class="field">
                        <label for="bean-type">"원두 구분"</label>
                        <select
                            id="bean-type"
                            prop:value=move || bean_type.get().as_str()
                            on:change=move |ev| {
                                if let Ok(bt) = event_target_value(&ev).parse::<BeanType>() {
                                    bean_type.set(bt);
                                    if bt == BeanType::Blend && blend_rows.get_untracked().is_empty() {
                                        let k1 = next_blend_key.get_untracked();
                                        next_blend_key.set(k1 + 2);
                                        blend_rows.set(vec![
                                            BlendRowDraft { key: k1, origin_name: String::new(), percentage: "50".to_string() },
                                            BlendRowDraft { key: k1 + 1, origin_name: String::new(), percentage: "50".to_string() },
                                        ]);
                                    }
                                }
                            }
                        >
                            {BeanType::all()
                                .into_iter()
                                .map(|bt| view! {
                                    <option value=bt.as_str() prop:selected=move || bean_type.get() == bt>
                                        {bt.label_ko()}
                                    </option>
                                })
                                .collect_view()}
                        </select>
                    </div>
                    <div class="field">
                        <label for="bean-flavor">"향미 (Flavor Notes)"</label>
                        <input
                            id="bean-flavor"
                            type="text"
                            autocomplete="off"
                            placeholder="예: 자스민, 복숭아, 베르가못"
                            prop:value=move || flavor_notes.get()
                            on:input=move |ev| flavor_notes.set(event_target_value(&ev))
                        />
                    </div>
                    <div class="field">
                        <label for="bean-url">"제품 링크 (URL)"</label>
                        <input
                            id="bean-url"
                            type="url"
                            autocomplete="off"
                            placeholder="https://..."
                            prop:value=move || purchase_url.get()
                            on:input=move |ev| purchase_url.set(event_target_value(&ev))
                        />
                    </div>
                    <div class="field field-full">
                        <label>"제품 이미지 (클립보드 붙여넣기 / 파일 선택)"</label>
                        <div
                            class="paste-zone"
                            tabindex="0"
                            role="region"
                            aria-label="이미지 붙여넣기 영역"
                            on:paste=handle_paste
                        >
                            <Show
                                when=move || image_data_url.get().is_some()
                                fallback=move || view! {
                                    <div class="paste-zone-empty">
                                        <p>"클릭 후 Ctrl+V로 붙여넣거나 파일을 선택하세요."</p>
                                        <label class="btn btn-sm">
                                            "이미지 파일 선택"
                                            <input
                                                type="file"
                                                accept="image/*"
                                                class="visually-hidden"
                                                on:change=handle_file_pick
                                            />
                                        </label>
                                    </div>
                                }
                            >
                                <div class="paste-zone-preview">
                                    <button
                                        type="button"
                                        class="paste-thumb-btn"
                                        aria-label="이미지 크게 보기"
                                        on:click=move |_| {
                                            if let Some(src) = image_data_url.get_untracked() {
                                                let alt = {
                                                    let n = name.get_untracked();
                                                    if n.trim().is_empty() { "제품 이미지".to_string() } else { n }
                                                };
                                                open_lightbox(src, alt);
                                            }
                                        }
                                    >
                                        <img
                                            class="paste-thumb"
                                            src=move || image_data_url.get().unwrap_or_default()
                                            alt="제품 이미지 미리보기"
                                        />
                                    </button>
                                    <div class="row">
                                        <button
                                            type="button"
                                            class="btn btn-sm"
                                            on:click=move |_| {
                                                if let Some(src) = image_data_url.get_untracked() {
                                                    let alt = {
                                                        let n = name.get_untracked();
                                                        if n.trim().is_empty() { "제품 이미지".to_string() } else { n }
                                                    };
                                                    open_lightbox(src, alt);
                                                }
                                            }
                                        >
                                            "크게 보기"
                                        </button>
                                        <label class="btn btn-sm">
                                            "이미지 변경"
                                            <input
                                                type="file"
                                                accept="image/*"
                                                class="visually-hidden"
                                                on:change=handle_file_pick
                                            />
                                        </label>
                                        <button
                                            type="button"
                                            class="btn btn-sm btn-danger"
                                            on:click=move |_| image_data_url.set(None)
                                        >
                                            "이미지 삭제"
                                        </button>
                                    </div>
                                </div>
                            </Show>
                        </div>
                    </div>
                </div>

                <Show when=move || bean_type.get() == BeanType::Blend>
                    <div class="sub-panel stack" style="gap: 0.7rem;">
                        <div class="row-between">
                            <strong>"블렌드 구성 원두 비율 (총합 100%)"</strong>
                            <div class="row">
                                <span class=move || {
                                    let s = blend_sum.get();
                                    if (s - 100.0).abs() <= 0.01 { "metric-chip positive" } else { "metric-chip warn" }
                                }>
                                    {move || format!("합계 {:.1}%", blend_sum.get())}
                                </span>
                                <button type="button" class="btn btn-sm" on:click=add_blend_row>
                                    "+ 원두 추가"
                                </button>
                            </div>
                        </div>
                        <For
                            each={move || blend_rows.get()}
                            key={|row| row.key}
                            children={move |row| {
                                let row_key = row.key;
                                view! {
                                    <div class="blend-row">
                                        <input
                                            type="text"
                                            autocomplete="off"
                                            placeholder="원두명 (예: 에티오피아 예가체프)"
                                            aria-label="블렌드 원두명"
                                            prop:value=move || {
                                                blend_rows.get().iter().find(|r| r.key == row_key).map(|r| r.origin_name.clone()).unwrap_or_default()
                                            }
                                            on:input=move |ev| {
                                                let val = event_target_value(&ev);
                                                blend_rows.update(|list| {
                                                    if let Some(item) = list.iter_mut().find(|r| r.key == row_key) {
                                                        item.origin_name = val;
                                                    }
                                                });
                                            }
                                        />
                                        <div class="blend-pct-wrap">
                                            <input
                                                type="number"
                                                autocomplete="off"
                                                step="0.5"
                                                min="0.5"
                                                max="100"
                                                placeholder="%"
                                                aria-label="블렌드 비율 퍼센트"
                                                prop:value=move || {
                                                    blend_rows.get().iter().find(|r| r.key == row_key).map(|r| r.percentage.clone()).unwrap_or_default()
                                                }
                                                on:input=move |ev| {
                                                    let val = event_target_value(&ev);
                                                    blend_rows.update(|list| {
                                                        if let Some(item) = list.iter_mut().find(|r| r.key == row_key) {
                                                            item.percentage = val;
                                                        }
                                                    });
                                                }
                                            />
                                            <span class="blend-pct-unit">"%"</span>
                                        </div>
                                        <button
                                            type="button"
                                            class="btn btn-sm btn-danger"
                                            on:click=move |_| {
                                                blend_rows.update(|list| list.retain(|r| r.key != row_key));
                                            }
                                        >
                                            "삭제"
                                        </button>
                                    </div>
                                }
                            }}
                        />
                    </div>
                </Show>

                // 4 Collapsible Bean Categories (Crop Info, Roast Info, Bean Qualities, Description)
                <details class="bean-category-details" open>
                    <summary class="bean-category-summary">
                        <span class="bean-category-title">"생두 · 산지 정보 (Crop Info)"</span>
                    </summary>
                    <div class="bean-category-body stack">
                        <div class="form-grid-3">
                            <Show when=move || user_prefs.get().bean_fields.crop_country>
                                <div class="field">
                                    <label for="bean-country">"국가"</label>
                                    <input id="bean-country" type="text" autocomplete="off" placeholder="예: 에티오피아" prop:value=move || country.get() on:input=move |ev| country.set(event_target_value(&ev)) />
                                </div>
                            </Show>
                            <Show when=move || user_prefs.get().bean_fields.crop_region>
                                <div class="field">
                                    <label for="bean-region">"지역"</label>
                                    <input id="bean-region" type="text" autocomplete="off" placeholder="예: Gedeb, Yirgacheffe" prop:value=move || region.get() on:input=move |ev| region.set(event_target_value(&ev)) />
                                </div>
                            </Show>
                            <Show when=move || user_prefs.get().bean_fields.crop_variety>
                                <div class="field">
                                    <label for="bean-variety">"품종"</label>
                                    <input id="bean-variety" type="text" autocomplete="off" placeholder="예: SL28, 게이샤" prop:value=move || variety.get() on:input=move |ev| variety.set(event_target_value(&ev)) />
                                </div>
                            </Show>
                            <Show when=move || user_prefs.get().bean_fields.crop_process>
                                <div class="field">
                                    <label for="bean-process">"가공 방식"</label>
                                    <input id="bean-process" type="text" autocomplete="off" placeholder="예: 워시드, 내추럴" prop:value=move || process.get() on:input=move |ev| process.set(event_target_value(&ev)) />
                                </div>
                            </Show>
                            <Show when=move || user_prefs.get().bean_fields.crop_altitude>
                                <div class="field">
                                    <label for="bean-altitude">"고도"</label>
                                    <input id="bean-altitude" type="text" autocomplete="off" placeholder="예: 1,950 - 2,100m" prop:value=move || altitude.get() on:input=move |ev| altitude.set(event_target_value(&ev)) />
                                </div>
                            </Show>
                            <Show when=move || user_prefs.get().bean_fields.crop_farm_producer>
                                <div class="field">
                                    <label for="bean-farm">"농장"</label>
                                    <input id="bean-farm" type="text" autocomplete="off" placeholder="예: Finca La Palma" prop:value=move || farm.get() on:input=move |ev| farm.set(event_target_value(&ev)) />
                                </div>
                                <div class="field">
                                    <label for="bean-station">"워싱스테이션"</label>
                                    <input id="bean-station" type="text" autocomplete="off" placeholder="예: Worka Sakaro" prop:value=move || washing_station.get() on:input=move |ev| washing_station.set(event_target_value(&ev)) />
                                </div>
                                <div class="field">
                                    <label for="bean-producer">"프로듀서 / 생산자"</label>
                                    <input id="bean-producer" type="text" autocomplete="off" placeholder="예: 생산자 이름" prop:value=move || producer.get() on:input=move |ev| producer.set(event_target_value(&ev)) />
                                </div>
                            </Show>
                            <Show when=move || user_prefs.get().bean_fields.crop_lot_id>
                                <div class="field">
                                    <div class="label-with-tip">
                                        <label for="bean-crop-lot">"생두 로트 번호"</label>
                                        <InfoTip id="tip-crop-lot" label="생두 로트 번호 설명" text="수입사나 산지 조합에서 특정 수확·가공 묶음을 식별하기 위해 부여하는 번호입니다." />
                                    </div>
                                    <input id="bean-crop-lot" type="text" autocomplete="off" placeholder="예: LOT-2026-01" prop:value=move || crop_lot_id.get() on:input=move |ev| crop_lot_id.set(event_target_value(&ev)) />
                                </div>
                            </Show>
                            <Show when=move || user_prefs.get().bean_fields.crop_year>
                                <div class="field">
                                    <label for="bean-crop-year">"수확 연도"</label>
                                    <input id="bean-crop-year" type="text" autocomplete="off" placeholder="예: 2026" prop:value=move || crop_year.get() on:input=move |ev| crop_year.set(event_target_value(&ev)) />
                                </div>
                            </Show>
                            <Show when=move || user_prefs.get().bean_fields.crop_harvest_date>
                                <div class="field">
                                    <label for="bean-harvest-date">"수확일"</label>
                                    <DateInput id="bean-harvest-date" value=harvest_date aria_label="수확일" />
                                </div>
                            </Show>
                        </div>
                        <Show when=move || !has_any_bean_crop_visible(&user_prefs.get().bean_fields)>
                            <p class="hint" style="margin: 0;">"표시 중인 필드가 없습니다."</p>
                        </Show>
                        <div class="category-field-editor-bar">
                            <button id="btn-bean-fields-crop" type="button" class="btn btn-sm field-editor-inline-btn" on:click=move |_| open_field_editor(BeanFieldCategory::Crop)>
                                "필드 편집"
                            </button>
                        </div>
                    </div>
                </details>

                <details class="bean-category-details" open>
                    <summary class="bean-category-summary">
                        <span class="bean-category-title">"로스팅 정보 (Roast Info)"</span>
                    </summary>
                    <div class="bean-category-body stack">
                        <div class="form-grid-3">
                            <Show when=move || user_prefs.get().bean_fields.roast_roaster_name>
                                <div class="field">
                                    <label for="bean-roastery">"로스팅 업체"</label>
                                    <RoasteryComboBox
                                        id="bean-roastery"
                                        value=roastery
                                        roasteries=roasteries
                                        api=api
                                        on_reload=on_reload
                                        on_notify=on_notify
                                        placeholder="로스팅 업체 검색·선택 또는 새 업체 입력"
                                    />
                                </div>
                            </Show>
                            <Show when=move || user_prefs.get().bean_fields.roast_level>
                                <div class="field">
                                    <label for="bean-roast-level">"배전도"</label>
                                    <select id="bean-roast-level" prop:value=move || roast_level.get() on:change=move |ev| roast_level.set(event_target_value(&ev))>
                                        <option value="" prop:selected=move || roast_level.get().is_empty()>"선택 안 함"</option>
                                        {RoastLevel::all().into_iter().map(|rl| view! {
                                            <option value=rl.as_str() prop:selected=move || roast_level.get() == rl.as_str()>{rl.label_ko()}</option>
                                        }).collect_view()}
                                    </select>
                                </div>
                            </Show>
                            <Show when=move || user_prefs.get().bean_fields.roast_date>
                                <div class="field">
                                    <label for="bean-roast-date">"로스팅 날짜"</label>
                                    <DateInput id="bean-roast-date" value=roast_date aria_label="로스팅 날짜" />
                                </div>
                            </Show>
                            <Show when=move || user_prefs.get().bean_fields.roast_recommended_degassing_date>
                                <div class="field">
                                    <label for="bean-degassing-date">"권장 디게싱 날짜"</label>
                                    <DateInput id="bean-degassing-date" value=recommended_degassing_date aria_label="권장 디게싱 날짜" />
                                </div>
                            </Show>
                            <Show when=move || user_prefs.get().bean_fields.roast_roaster_type>
                                <div class="field">
                                    <div class="label-with-tip">
                                        <label for="bean-roaster-type">"로스터기 종류"</label>
                                        <InfoTip id="tip-roaster-type" label="로스터기 종류 설명" text="반열풍·직화·열풍(예: Giesen, Loring, Probat 등) 로스팅 장비 방식입니다. 열풍식은 보통 깔끔하고 밝은 인상이 강합니다." />
                                    </div>
                                    <input id="bean-roaster-type" type="text" autocomplete="off" placeholder="예: Loring S15 (열풍)" prop:value=move || roaster_type.get() on:input=move |ev| roaster_type.set(event_target_value(&ev)) />
                                </div>
                            </Show>
                            <Show when=move || user_prefs.get().bean_fields.roast_lot_id>
                                <div class="field">
                                    <div class="label-with-tip">
                                        <label for="bean-roast-lot">"로스팅 로트 번호"</label>
                                        <InfoTip id="tip-roast-lot" label="로스팅 로트 번호 설명" text="로스터리에서 개별 배치(회차)를 관리하기 위해 기록하는 로트 번호입니다." />
                                    </div>
                                    <input id="bean-roast-lot" type="text" autocomplete="off" placeholder="예: R-2026-118" prop:value=move || roast_lot_id.get() on:input=move |ev| roast_lot_id.set(event_target_value(&ev)) />
                                </div>
                            </Show>
                            <Show when=move || user_prefs.get().bean_fields.roast_duration>
                                <div class="field">
                                    <label for="bean-roast-duration">"로스팅 시간"</label>
                                    <input id="bean-roast-duration" type="text" autocomplete="off" placeholder="예: 09:45" prop:value=move || roast_duration.get() on:input=move |ev| roast_duration.set(event_target_value(&ev)) />
                                </div>
                            </Show>
                        </div>
                        <Show when=move || !has_any_bean_roast_visible(&user_prefs.get().bean_fields)>
                            <p class="hint" style="margin: 0;">"표시 중인 필드가 없습니다."</p>
                        </Show>
                        <div class="category-field-editor-bar">
                            <button id="btn-bean-fields-roast" type="button" class="btn btn-sm field-editor-inline-btn" on:click=move |_| open_field_editor(BeanFieldCategory::Roast)>
                                "필드 편집"
                            </button>
                        </div>
                    </div>
                </details>

                <details class="bean-category-details">
                    <summary class="bean-category-summary">
                        <span class="bean-category-title">"원두 품질 지표 (Bean Qualities)"</span>
                    </summary>
                    <div class="bean-category-body stack">
                        <Show when=move || user_prefs.get().bean_fields.quality_roaster_indicators>
                            <div class="form-grid-3">
                                <SphereRatingInput label="산미 (Acidity)" value=acidity />
                                <SphereRatingInput label="무게감 / 바디감 (Body)" value=body />
                                <SphereRatingInput label="발효도 (Fermentation)" value=fermentation />
                            </div>
                        </Show>

                        <div class="form-grid-3">
                            <Show when=move || user_prefs.get().bean_fields.quality_size_grade>
                                <div class="field">
                                    <div class="label-with-tip">
                                        <label for="bean-size-grade">"크기 등급"</label>
                                        <InfoTip id="tip-size-grade" label="크기 등급 설명" text="케냐 AA, 콜롬비아 수프리모, 에티오피아 G1처럼 산지별로 생두 크기·결점두를 분류하는 등급입니다." />
                                    </div>
                                    <input id="bean-size-grade" type="text" autocomplete="off" placeholder="예: AA, Supremo, G1" prop:value=move || size_grade.get() on:input=move |ev| size_grade.set(event_target_value(&ev)) />
                                </div>
                            </Show>
                            <Show when=move || user_prefs.get().bean_fields.quality_roast_color>
                                <div class="field">
                                    <div class="label-with-tip">
                                        <label for="bean-roast-color">"로스팅 색도"</label>
                                        <InfoTip id="tip-roast-color" label="로스팅 색도 설명" text="Agtron·ColorTrack 등으로 측정한 원두 밝기 수치입니다. 숫자가 높을수록 약배전, 낮을수록 강배전입니다." />
                                    </div>
                                    <input id="bean-roast-color" type="text" autocomplete="off" placeholder="예: Agtron 68" prop:value=move || roast_color.get() on:input=move |ev| roast_color.set(event_target_value(&ev)) />
                                </div>
                            </Show>
                            <Show when=move || user_prefs.get().bean_fields.quality_moisture>
                                <div class="field">
                                    <div class="label-with-tip">
                                        <label for="bean-moisture">"수분율"</label>
                                        <InfoTip id="tip-moisture" label="수분율 설명" text="생두 또는 원두 내부의 수분 비율(%)입니다. 스페셜티 생두는 보통 10~12% 수준이 신선도 기준으로 사용됩니다." />
                                    </div>
                                    <input id="bean-moisture" type="text" autocomplete="off" placeholder="예: 10.8%" prop:value=move || moisture.get() on:input=move |ev| moisture.set(event_target_value(&ev)) />
                                </div>
                            </Show>
                            <Show when=move || user_prefs.get().bean_fields.quality_bulk_density>
                                <div class="field">
                                    <div class="label-with-tip">
                                        <label for="bean-bulk-density">"겉보기 밀도"</label>
                                        <InfoTip id="tip-bulk-density" label="겉보기 밀도 설명" text="원두 사이 빈 공간을 포함한 부피 대비 무게(g/mL 또는 g/L)입니다. 밀도가 높을수록 조직이 치밀해 열을 더 잘 견딥니다." />
                                    </div>
                                    <input id="bean-bulk-density" type="text" autocomplete="off" placeholder="예: 0.71 g/mL" prop:value=move || bulk_density.get() on:input=move |ev| bulk_density.set(event_target_value(&ev)) />
                                </div>
                            </Show>
                            <Show when=move || user_prefs.get().bean_fields.quality_true_density>
                                <div class="field">
                                    <div class="label-with-tip">
                                        <label for="bean-true-density">"진밀도"</label>
                                        <InfoTip id="tip-true-density" label="진밀도 설명" text="원두 알갱이 사이의 빈 공간을 제외한 순수 원두 자체의 밀도(g/mL)입니다." />
                                    </div>
                                    <input id="bean-true-density" type="text" autocomplete="off" placeholder="예: 1.22 g/mL" prop:value=move || true_density.get() on:input=move |ev| true_density.set(event_target_value(&ev)) />
                                </div>
                            </Show>
                            <Show when=move || user_prefs.get().bean_fields.quality_avg_bean_diameter>
                                <div class="field">
                                    <label for="bean-avg-dia">"평균 원두 직경"</label>
                                    <input id="bean-avg-dia" type="text" autocomplete="off" placeholder="예: 6.8mm" prop:value=move || avg_bean_diameter.get() on:input=move |ev| avg_bean_diameter.set(event_target_value(&ev)) />
                                </div>
                            </Show>
                            <Show when=move || user_prefs.get().bean_fields.quality_screen_size>
                                <div class="field">
                                    <div class="label-with-tip">
                                        <label for="bean-screen-size">"스크린 사이즈"</label>
                                        <InfoTip id="tip-screen-size" label="스크린 사이즈 설명" text="생두를 거르는 체의 구멍 크기(1/64인치 단위)입니다. 예: 16/18은 비교적 큰 생두를 의미합니다." />
                                    </div>
                                    <input id="bean-screen-size" type="text" autocomplete="off" placeholder="예: 16/18" prop:value=move || screen_size.get() on:input=move |ev| screen_size.set(event_target_value(&ev)) />
                                </div>
                            </Show>
                        </div>
                        <Show when=move || !has_any_bean_quality_visible(&user_prefs.get().bean_fields)>
                            <p class="hint" style="margin: 0;">"표시 중인 필드가 없습니다."</p>
                        </Show>
                        <div class="category-field-editor-bar">
                            <button id="btn-bean-fields-quality" type="button" class="btn btn-sm field-editor-inline-btn" on:click=move |_| open_field_editor(BeanFieldCategory::Quality)>
                                "필드 편집"
                            </button>
                        </div>
                    </div>
                </details>

                <details class="bean-category-details" open>
                    <summary class="bean-category-summary">
                        <span class="bean-category-title">"설명 · 메모 (Description)"</span>
                    </summary>
                    <div class="bean-category-body stack">
                        <div class="field">
                            <label for="bean-memo">"자유 메모"</label>
                            <textarea
                                id="bean-memo"
                                autocomplete="off"
                                rows="4"
                                placeholder="추출 팁, 보관 상태, 향미 변화, 로스터 설명 등을 자유롭게 작성하세요..."
                                prop:value=move || memo.get()
                                on:input=move |ev| memo.set(event_target_value(&ev))
                            ></textarea>
                        </div>
                    </div>
                </details>

                <div class="row-between">
                    <label class="checkbox-inline" for="bean-archived">
                        <input
                            id="bean-archived"
                            type="checkbox"
                            class="checkbox-custom"
                            prop:checked=move || is_archived.get()
                            on:change=move |ev| is_archived.set(event_target_checked(&ev))
                        />
                        <span>"원두 소진 (아카이빙 · 커피 노트 원두 선택 목록에서 숨김)"</span>
                    </label>
                    <div class="row">
                        <button type="button" class="btn" on:click=close_editor_bean>
                            "취소"
                        </button>
                        <button type="submit" class="btn btn-primary" disabled=move || saving.get()>
                            {move || if saving.get() { "저장 중..." } else if editing_id.get().is_some() { "원두 수정 저장" } else { "원두 저장" }}
                        </button>
                    </div>
                </div>
            </form>
            </Show>


            <dialog
                node_ref=detail_dialog_ref
                class="confirm-dialog bean-detail-dialog"
                aria-labelledby="bean-detail-title"
                on:close=move |_| detail_bean.set(None)
            >
                {move || detail_bean.get().map(|bean| {
                    let bf = user_prefs.get().bean_fields;
                    let today = today_local_date();
                    let elapsed = bean.days_since_roast(today).map(format_roast_elapsed);
                    let degas = bean.days_until_degassing(today).map(format_degassing_status);
                    let has_blend = bean.bean_type == BeanType::Blend && !bean.blend_components.is_empty();
                    let has_crop = (bf.crop_country && bean.country.is_some())
                        || (bf.crop_region && bean.region.is_some())
                        || (bf.crop_farm_producer
                            && (bean.farm.is_some()
                                || bean.washing_station.is_some()
                                || bean.producer.is_some()))
                        || (bf.crop_variety && bean.variety.is_some())
                        || (bf.crop_process && bean.process.is_some())
                        || (bf.crop_altitude && bean.altitude.is_some())
                        || (bf.crop_lot_id && bean.crop_lot_id.is_some())
                        || (bf.crop_year && bean.crop_year.is_some())
                        || (bf.crop_harvest_date && bean.harvest_date.is_some());
                    let has_roast = (bf.roast_date && bean.roast_date.is_some())
                        || (bf.roast_roaster_name && bean.roastery.is_some())
                        || (bf.roast_roaster_type && bean.roaster_type.is_some())
                        || (bf.roast_level && bean.roast_level.is_some())
                        || (bf.roast_lot_id && bean.roast_lot_id.is_some())
                        || (bf.roast_duration && bean.roast_duration.is_some())
                        || (bf.roast_recommended_degassing_date
                            && bean.recommended_degassing_date.is_some());
                    let has_quality = (bf.quality_roaster_indicators
                        && (bean.acidity.is_some()
                            || bean.body.is_some()
                            || bean.fermentation.is_some()))
                        || (bf.quality_roast_color && bean.roast_color.is_some())
                        || (bf.quality_moisture && bean.moisture.is_some())
                        || (bf.quality_bulk_density && bean.bulk_density.is_some())
                        || (bf.quality_true_density && bean.true_density.is_some())
                        || (bf.quality_avg_bean_diameter && bean.avg_bean_diameter.is_some())
                        || (bf.quality_screen_size && bean.screen_size.is_some())
                        || (bf.quality_size_grade && bean.size_grade.is_some());
                    let title = bean.display_name(show_archive.get());
                    let visible_memo = bean.memo;
                    let safe_url = bean.purchase_url.as_deref().and_then(safe_external_url);
                    let has_any_detail = has_blend
                        || has_crop
                        || has_roast
                        || has_quality
                        || visible_memo.is_some()
                        || bean.image_data_url.is_some()
                        || safe_url.is_some();
                    view! {
                        <div class="row-between">
                            <h1 id="bean-detail-title">{title}</h1>
                            <button type="button" class="btn btn-sm" on:click=move |_| close_detail()>
                                "닫기"
                            </button>
                        </div>

                        {bean.image_data_url.map(|src| {
                            let src_click = src.clone();
                            let src_btn = src.clone();
                            let alt_click = bean.name.clone();
                            let alt_btn = bean.name.clone();
                            view! {
                                <div class="bean-detail-image-wrap">
                                    <button
                                        type="button"
                                        class="bean-detail-image-btn"
                                        aria-label="원본 크기로 크게 보기"
                                        on:click=move |_| open_lightbox(src_click.clone(), alt_click.clone())
                                    >
                                        <img class="bean-detail-image" src=src alt=bean.name.clone() />
                                    </button>
                                    <div class="row" style="justify-content: flex-end;">
                                        <button
                                            type="button"
                                            class="btn btn-sm"
                                            on:click=move |_| open_lightbox(src_btn.clone(), alt_btn.clone())
                                        >
                                            "크게 보기"
                                        </button>
                                    </div>
                                </div>
                            }
                        })}

                        <div class="metric-strip">
                            <span class="metric-chip positive">{bean.bean_type.label_ko()}</span>
                            {bf.roast_roaster_name.then_some(bean.roastery.clone()).flatten().map(|r| view! { <span class="metric-chip">{r}</span> })}
                            {bf.roast_date.then_some(bean.roast_date.clone()).flatten().map(|d| view! { <span class="metric-chip">{format!("로스팅 {d}")}</span> })}
                            {(bf.roast_date && elapsed.is_some()).then_some(elapsed).flatten().map(|el| view! { <span class="metric-chip positive">{el}</span> })}
                            {bf.roast_level.then_some(bean.roast_level).flatten().map(|rl| view! { <span class="metric-chip">{rl.label_ko()}</span> })}
                            {bf.roast_recommended_degassing_date.then(|| bean.recommended_degassing_date.clone().zip(degas)).flatten().map(|(dd, dl)| view! {
                                <span class="metric-chip warn">{format!("{dl} ({dd})")}</span>
                            })}
                        </div>

                        {bean.flavor_notes.map(|fl| view! {
                            <p style="margin: 0;"><strong>"향미: "</strong>{fl}</p>
                        })}

                        {has_blend.then(|| view! {
                            <div class="sub-panel stack" style="gap: 0.45rem;">
                                <strong>"블렌드 배합 비율"</strong>
                                <div class="blend-detail-list">
                                    {bean.blend_components.into_iter().map(|c| {
                                        let pct_str = format!("{}%", format_half_score(c.percentage));
                                        let bar_width = format!("width: {:.1}%;", c.percentage.clamp(0.0, 100.0));
                                        view! {
                                            <div class="blend-detail-row">
                                                <div class="row-between">
                                                    <span>{c.origin_name}</span>
                                                    <span class="blend-detail-pct">{pct_str}</span>
                                                </div>
                                                <div class="blend-bar-track">
                                                    <div class="blend-bar-fill" style=bar_width></div>
                                                </div>
                                            </div>
                                        }
                                    }).collect_view()}
                                </div>
                            </div>
                        })}

                        {has_crop.then(|| view! {
                            <details class="bean-category-details" open>
                                <summary class="bean-category-summary"><span class="bean-category-title">"생두 · 산지 정보 (Crop Info)"</span></summary>
                                <div class="bean-category-body">
                                    <dl class="detail-dl">
                                        {bf.crop_country.then_some(bean.country).flatten().map(|v| view! { <div><dt>"국가"</dt><dd>{v}</dd></div> })}
                                        {bf.crop_region.then_some(bean.region).flatten().map(|v| view! { <div><dt>"지역"</dt><dd>{v}</dd></div> })}
                                        {bf.crop_farm_producer.then_some(bean.farm).flatten().map(|v| view! { <div><dt>"농장"</dt><dd>{v}</dd></div> })}
                                        {bf.crop_farm_producer.then_some(bean.washing_station).flatten().map(|v| view! { <div><dt>"워싱스테이션"</dt><dd>{v}</dd></div> })}
                                        {bf.crop_farm_producer.then_some(bean.producer).flatten().map(|v| view! { <div><dt>"프로듀서"</dt><dd>{v}</dd></div> })}
                                        {bf.crop_variety.then_some(bean.variety).flatten().map(|v| view! { <div><dt>"품종"</dt><dd>{v}</dd></div> })}
                                        {bf.crop_process.then_some(bean.process).flatten().map(|v| view! { <div><dt>"가공 방식"</dt><dd>{v}</dd></div> })}
                                        {bf.crop_altitude.then_some(bean.altitude).flatten().map(|v| view! { <div><dt>"고도"</dt><dd>{v}</dd></div> })}
                                        {bf.crop_lot_id.then_some(bean.crop_lot_id).flatten().map(|v| view! { <div><dt>"생두 로트 번호"</dt><dd>{v}</dd></div> })}
                                        {bf.crop_year.then_some(bean.crop_year).flatten().map(|v| view! { <div><dt>"수확 연도"</dt><dd>{v}</dd></div> })}
                                        {bf.crop_harvest_date.then_some(bean.harvest_date).flatten().map(|v| view! { <div><dt>"수확일"</dt><dd>{v}</dd></div> })}
                                    </dl>
                                </div>
                            </details>
                        })}

                        {has_roast.then(|| view! {
                            <details class="bean-category-details" open>
                                <summary class="bean-category-summary"><span class="bean-category-title">"로스팅 정보 (Roast Info)"</span></summary>
                                <div class="bean-category-body">
                                    <dl class="detail-dl">
                                        {bf.roast_roaster_name.then_some(bean.roastery).flatten().map(|v| view! { <div><dt>"로스팅 업체"</dt><dd>{v}</dd></div> })}
                                        {bf.roast_date.then_some(bean.roast_date).flatten().map(|v| view! { <div><dt>"로스팅 날짜"</dt><dd>{v}</dd></div> })}
                                        {bf.roast_roaster_type.then_some(bean.roaster_type).flatten().map(|v| view! { <div><dt>"로스터기 종류"</dt><dd>{v}</dd></div> })}
                                        {bf.roast_level.then_some(bean.roast_level).flatten().map(|rl| view! { <div><dt>"배전도"</dt><dd>{rl.label_ko()}</dd></div> })}
                                        {bf.roast_lot_id.then_some(bean.roast_lot_id).flatten().map(|v| view! { <div><dt>"로스팅 로트 번호"</dt><dd>{v}</dd></div> })}
                                        {bf.roast_duration.then_some(bean.roast_duration).flatten().map(|v| view! { <div><dt>"로스팅 시간"</dt><dd>{v}</dd></div> })}
                                        {bf.roast_recommended_degassing_date.then_some(bean.recommended_degassing_date).flatten().map(|v| view! { <div><dt>"권장 디게싱 날짜"</dt><dd>{v}</dd></div> })}
                                    </dl>
                                </div>
                            </details>
                        })}

                        {has_quality.then(|| view! {
                            <details class="bean-category-details" open>
                                <summary class="bean-category-summary"><span class="bean-category-title">"원두 품질 지표 (Bean Qualities)"</span></summary>
                                <div class="bean-category-body stack" style="gap: 0.55rem;">
                                    {bf.quality_roaster_indicators.then_some(bean.acidity).flatten().map(|v| view! { <RatingBar label="산미" value=v /> })}
                                    {bf.quality_roaster_indicators.then_some(bean.body).flatten().map(|v| view! { <RatingBar label="무게감 / 바디감" value=v /> })}
                                    {bf.quality_roaster_indicators.then_some(bean.fermentation).flatten().map(|v| view! { <RatingBar label="발효도" value=v /> })}
                                    <dl class="detail-dl">
                                        {bf.quality_roast_color.then_some(bean.roast_color).flatten().map(|v| view! { <div><dt>"로스팅 색도"</dt><dd>{v}</dd></div> })}
                                        {bf.quality_moisture.then_some(bean.moisture).flatten().map(|v| view! { <div><dt>"수분율"</dt><dd>{v}</dd></div> })}
                                        {bf.quality_bulk_density.then_some(bean.bulk_density).flatten().map(|v| view! { <div><dt>"겉보기 밀도"</dt><dd>{v}</dd></div> })}
                                        {bf.quality_true_density.then_some(bean.true_density).flatten().map(|v| view! { <div><dt>"진밀도"</dt><dd>{v}</dd></div> })}
                                        {bf.quality_avg_bean_diameter.then_some(bean.avg_bean_diameter).flatten().map(|v| view! { <div><dt>"평균 원두 직경"</dt><dd>{v}</dd></div> })}
                                        {bf.quality_screen_size.then_some(bean.screen_size).flatten().map(|v| view! { <div><dt>"스크린 사이즈"</dt><dd>{v}</dd></div> })}
                                        {bf.quality_size_grade.then_some(bean.size_grade).flatten().map(|v| view! { <div><dt>"크기 등급"</dt><dd>{v}</dd></div> })}
                                    </dl>
                                </div>
                            </details>
                        })}

                        {visible_memo.map(|m| view! {
                            <details class="bean-category-details" open>
                                <summary class="bean-category-summary"><span class="bean-category-title">"설명 · 메모 (Description)"</span></summary>
                                <div class="bean-category-body">
                                    <p style="margin: 0; white-space: pre-wrap;">{m}</p>
                                </div>
                            </details>
                        })}

                        {safe_url.map(|href| {
                            let href_click = href.clone();
                            view! {
                                <div>
                                    <button
                                        type="button"
                                        class="btn btn-sm"
                                        on:click=move |_| {
                                            let url = href_click.clone();
                                            leptos::task::spawn_local(async move {
                                                if let Err(err) = crate::api::open_external_url(&url).await {
                                                    on_notify.run((err, true));
                                                }
                                            });
                                        }
                                    >
                                        "제품 링크 열기 ↗"
                                    </button>
                                </div>
                            }
                        })}

                        {(!has_any_detail).then(|| view! {
                            <p class="hint" style="margin: 0;">"추가 상세 정보가 없습니다."</p>
                        })}
                    }
                })}
            </dialog>

            <dialog
                node_ref=lightbox_dialog_ref
                class="confirm-dialog image-lightbox-dialog"
                aria-label="제품 이미지 원본 보기"
                on:click=move |ev| {
                    #[cfg(target_arch = "wasm32")]
                    {
                        use wasm_bindgen::JsCast;
                        if let Some(target) = ev.target()
                            && let Some(dlg) = lightbox_dialog_ref.get()
                        {
                            let dlg_el: &web_sys::Element = dlg.as_ref();
                            if target.dyn_ref::<web_sys::Element>() == Some(dlg_el) {
                                close_lightbox();
                            }
                        }
                    }
                    #[cfg(not(target_arch = "wasm32"))]
                    let _ = ev;
                }
                on:close=move |_| lightbox_img.set(None)
            >
                {move || lightbox_img.get().map(|(src, alt)| view! {
                    <div class="row-between">
                        <h2 class="card-title" style="margin: 0;">{alt.clone()}</h2>
                        <button type="button" class="btn btn-sm" on:click=move |_| close_lightbox()>
                            "닫기"
                        </button>
                    </div>
                    <div class="lightbox-body">
                        <img class="lightbox-img" src=src alt=alt />
                    </div>
                })}
            </dialog>

            <dialog
                node_ref=field_editor_dialog_ref
                class="confirm-dialog field-editor-dialog"
                aria-labelledby="bean-field-editor-title"
                on:click=move |ev| {
                    #[cfg(target_arch = "wasm32")]
                    {
                        use wasm_bindgen::JsCast;
                        if let Some(target) = ev.target()
                            && let Some(dlg) = field_editor_dialog_ref.get()
                        {
                            let dlg_el: &web_sys::Element = dlg.as_ref();
                            if target.dyn_ref::<web_sys::Element>() == Some(dlg_el) {
                                let rect = dlg_el.get_bounding_client_rect();
                                let x = f64::from(ev.client_x());
                                let y = f64::from(ev.client_y());
                                let inside = x >= rect.left()
                                    && x <= rect.right()
                                    && y >= rect.top()
                                    && y <= rect.bottom();
                                if !inside {
                                    close_field_editor();
                                }
                            }
                        }
                    }
                    #[cfg(not(target_arch = "wasm32"))]
                    let _ = ev;
                }
            >
                <div class="row-between">
                    <div class="label-with-tip">
                        <h1 id="bean-field-editor-title">
                            {move || match active_field_category.get() {
                                Some(cat) => format!("{} — 필드 편집", cat.title_ko()),
                                None => "필드 편집".to_string(),
                            }}
                        </h1>
                        <InfoTip id="tip-bean-field-editor" label="필드 편집 설명" text="숨긴 항목의 기존 값은 그대로 보존되며, 다시 켜면 바로 표시됩니다." />
                    </div>
                    <button type="button" class="btn btn-sm" on:click=move |_| close_field_editor()>
                        "닫기"
                    </button>
                </div>

                <div class="stack" style="gap: 0.9rem;">
                    {move || match active_field_category.get() {
                        Some(BeanFieldCategory::Crop) => view! {
                            <section class="field-editor-section">
                                <div class="field-editor-grid">
                                    <label class="checkbox-inline"><input id="bean-field-opt-crop-country" type="checkbox" class="checkbox-custom" prop:checked=move || user_prefs.get().bean_fields.crop_country on:change=move |ev| update_field_cfg(|c, v| c.crop_country = v, event_target_checked(&ev)) /><span>"국가"</span></label>
                                    <label class="checkbox-inline"><input type="checkbox" class="checkbox-custom" prop:checked=move || user_prefs.get().bean_fields.crop_region on:change=move |ev| update_field_cfg(|c, v| c.crop_region = v, event_target_checked(&ev)) /><span>"지역"</span></label>
                                    <label class="checkbox-inline"><input type="checkbox" class="checkbox-custom" prop:checked=move || user_prefs.get().bean_fields.crop_farm_producer on:change=move |ev| update_field_cfg(|c, v| c.crop_farm_producer = v, event_target_checked(&ev)) /><span>"농장 / 생산자"</span></label>
                                    <label class="checkbox-inline"><input type="checkbox" class="checkbox-custom" prop:checked=move || user_prefs.get().bean_fields.crop_variety on:change=move |ev| update_field_cfg(|c, v| c.crop_variety = v, event_target_checked(&ev)) /><span>"품종"</span></label>
                                    <label class="checkbox-inline"><input type="checkbox" class="checkbox-custom" prop:checked=move || user_prefs.get().bean_fields.crop_process on:change=move |ev| update_field_cfg(|c, v| c.crop_process = v, event_target_checked(&ev)) /><span>"가공 방식"</span></label>
                                    <label class="checkbox-inline"><input type="checkbox" class="checkbox-custom" prop:checked=move || user_prefs.get().bean_fields.crop_altitude on:change=move |ev| update_field_cfg(|c, v| c.crop_altitude = v, event_target_checked(&ev)) /><span>"고도"</span></label>
                                    <label class="checkbox-inline"><input id="bean-field-opt-crop-lot" type="checkbox" class="checkbox-custom" prop:checked=move || user_prefs.get().bean_fields.crop_lot_id on:change=move |ev| update_field_cfg(|c, v| c.crop_lot_id = v, event_target_checked(&ev)) /><span>"생두 로트 번호"</span></label>
                                    <label class="checkbox-inline"><input type="checkbox" class="checkbox-custom" prop:checked=move || user_prefs.get().bean_fields.crop_year on:change=move |ev| update_field_cfg(|c, v| c.crop_year = v, event_target_checked(&ev)) /><span>"수확 연도"</span></label>
                                    <label class="checkbox-inline"><input type="checkbox" class="checkbox-custom" prop:checked=move || user_prefs.get().bean_fields.crop_harvest_date on:change=move |ev| update_field_cfg(|c, v| c.crop_harvest_date = v, event_target_checked(&ev)) /><span>"수확일"</span></label>
                                </div>
                            </section>
                        }.into_any(),
                        Some(BeanFieldCategory::Roast) => view! {
                            <section class="field-editor-section">
                                <div class="field-editor-grid">
                                    <label class="checkbox-inline"><input type="checkbox" class="checkbox-custom" prop:checked=move || user_prefs.get().bean_fields.roast_date on:change=move |ev| update_field_cfg(|c, v| c.roast_date = v, event_target_checked(&ev)) /><span>"로스팅 날짜"</span></label>
                                    <label class="checkbox-inline"><input type="checkbox" class="checkbox-custom" prop:checked=move || user_prefs.get().bean_fields.roast_roaster_name on:change=move |ev| update_field_cfg(|c, v| c.roast_roaster_name = v, event_target_checked(&ev)) /><span>"로스팅 업체"</span></label>
                                    <label class="checkbox-inline"><input type="checkbox" class="checkbox-custom" prop:checked=move || user_prefs.get().bean_fields.roast_roaster_type on:change=move |ev| update_field_cfg(|c, v| c.roast_roaster_type = v, event_target_checked(&ev)) /><span>"로스터기 종류"</span></label>
                                    <label class="checkbox-inline"><input type="checkbox" class="checkbox-custom" prop:checked=move || user_prefs.get().bean_fields.roast_level on:change=move |ev| update_field_cfg(|c, v| c.roast_level = v, event_target_checked(&ev)) /><span>"배전도"</span></label>
                                    <label class="checkbox-inline"><input type="checkbox" class="checkbox-custom" prop:checked=move || user_prefs.get().bean_fields.roast_lot_id on:change=move |ev| update_field_cfg(|c, v| c.roast_lot_id = v, event_target_checked(&ev)) /><span>"로스팅 로트 번호"</span></label>
                                    <label class="checkbox-inline"><input type="checkbox" class="checkbox-custom" prop:checked=move || user_prefs.get().bean_fields.roast_duration on:change=move |ev| update_field_cfg(|c, v| c.roast_duration = v, event_target_checked(&ev)) /><span>"로스팅 시간"</span></label>
                                    <label class="checkbox-inline"><input type="checkbox" class="checkbox-custom" prop:checked=move || user_prefs.get().bean_fields.roast_recommended_degassing_date on:change=move |ev| update_field_cfg(|c, v| c.roast_recommended_degassing_date = v, event_target_checked(&ev)) /><span>"권장 디게싱 날짜"</span></label>
                                </div>
                            </section>
                        }.into_any(),
                        Some(BeanFieldCategory::Quality) => view! {
                            <section class="field-editor-section">
                                <div class="field-editor-grid">
                                    <label class="checkbox-inline"><input type="checkbox" class="checkbox-custom" prop:checked=move || user_prefs.get().bean_fields.quality_roaster_indicators on:change=move |ev| update_field_cfg(|c, v| c.quality_roaster_indicators = v, event_target_checked(&ev)) /><span>"로스터 지표 (산미·바디·발효도)"</span></label>
                                    <label class="checkbox-inline"><input type="checkbox" class="checkbox-custom" prop:checked=move || user_prefs.get().bean_fields.quality_roast_color on:change=move |ev| update_field_cfg(|c, v| c.quality_roast_color = v, event_target_checked(&ev)) /><span>"로스팅 색도"</span></label>
                                    <label class="checkbox-inline"><input type="checkbox" class="checkbox-custom" prop:checked=move || user_prefs.get().bean_fields.quality_moisture on:change=move |ev| update_field_cfg(|c, v| c.quality_moisture = v, event_target_checked(&ev)) /><span>"수분율"</span></label>
                                    <label class="checkbox-inline"><input type="checkbox" class="checkbox-custom" prop:checked=move || user_prefs.get().bean_fields.quality_bulk_density on:change=move |ev| update_field_cfg(|c, v| c.quality_bulk_density = v, event_target_checked(&ev)) /><span>"겉보기 밀도"</span></label>
                                    <label class="checkbox-inline"><input type="checkbox" class="checkbox-custom" prop:checked=move || user_prefs.get().bean_fields.quality_true_density on:change=move |ev| update_field_cfg(|c, v| c.quality_true_density = v, event_target_checked(&ev)) /><span>"진밀도"</span></label>
                                    <label class="checkbox-inline"><input type="checkbox" class="checkbox-custom" prop:checked=move || user_prefs.get().bean_fields.quality_avg_bean_diameter on:change=move |ev| update_field_cfg(|c, v| c.quality_avg_bean_diameter = v, event_target_checked(&ev)) /><span>"평균 원두 직경"</span></label>
                                    <label class="checkbox-inline"><input type="checkbox" class="checkbox-custom" prop:checked=move || user_prefs.get().bean_fields.quality_screen_size on:change=move |ev| update_field_cfg(|c, v| c.quality_screen_size = v, event_target_checked(&ev)) /><span>"스크린 사이즈"</span></label>
                                    <label class="checkbox-inline"><input type="checkbox" class="checkbox-custom" prop:checked=move || user_prefs.get().bean_fields.quality_size_grade on:change=move |ev| update_field_cfg(|c, v| c.quality_size_grade = v, event_target_checked(&ev)) /><span>"크기 등급"</span></label>
                                </div>
                            </section>
                        }.into_any(),
                        None => view! { <div /> }.into_any(),
                    }}
                </div>

                <div class="dialog-actions">
                    <button
                        id="btn-bean-field-reset"
                        type="button"
                        class="btn btn-sm"
                        on:click=move |_| reset_field_category()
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
fn SphereRatingInput(label: &'static str, value: RwSignal<Option<f64>>) -> impl IntoView {
    view! {
        <div class="field">
            <div class="row-between" style="gap: 0.35rem;">
                <label>{label}</label>
                <span class="sphere-readout">
                    {move || match value.get() {
                        Some(v) => format!("{} / 5", format_half_score(v)),
                        None => "미지정".to_string(),
                    }}
                </span>
            </div>
            <div class="sphere-rating" role="group" aria-label=label>
                <div class="sphere-group">
                    {(1u8..=5u8)
                        .map(|i| {
                            let half_val = f64::from(i) - 0.5;
                            let full_val = f64::from(i);
                            let state_class = move || match value.get() {
                                Some(v) if v + 1e-6 >= full_val => "sphere-item full",
                                Some(v) if v + 1e-6 >= half_val => "sphere-item half",
                                _ => "sphere-item empty",
                            };
                            view! {
                                <span class=state_class>
                                    <button
                                        type="button"
                                        class="sphere-half-left"
                                        aria-label=format!("{label} {half_val}점")
                                        title=format!("{half_val}점")
                                        on:click=move |_| {
                                            if value.get_untracked().is_some_and(|v| (v - half_val).abs() < 1e-6) {
                                                value.set(None);
                                            } else {
                                                value.set(Some(half_val));
                                            }
                                        }
                                    ></button>
                                    <button
                                        type="button"
                                        class="sphere-half-right"
                                        aria-label=format!("{label} {full_val}점")
                                        title=format!("{full_val}점")
                                        on:click=move |_| {
                                            if value.get_untracked().is_some_and(|v| (v - full_val).abs() < 1e-6) {
                                                value.set(None);
                                            } else {
                                                value.set(Some(full_val));
                                            }
                                        }
                                    ></button>
                                </span>
                            }
                        })
                        .collect_view()}
                </div>
                <Show when=move || value.get().is_some()>
                    <button
                        type="button"
                        class="sphere-clear-btn"
                        aria-label=format!("{label} 초기화")
                        title="초기화"
                        on:click=move |_| value.set(None)
                    >
                        "×"
                    </button>
                </Show>
            </div>
        </div>
    }
}

#[component]
fn RatingBar(label: &'static str, value: f64) -> impl IntoView {
    let formatted = format_half_score(value);
    view! {
        <div class="rating-bar-row">
            <span class="rating-bar-label">{label}</span>
            <div class="sphere-group sphere-group-readonly" aria-label=format!("{label} {formatted} / 5")>
                {(1u8..=5u8)
                    .map(|i| {
                        let half_val = f64::from(i) - 0.5;
                        let full_val = f64::from(i);
                        let cls = if value + 1e-6 >= full_val {
                            "sphere-item full"
                        } else if value + 1e-6 >= half_val {
                            "sphere-item half"
                        } else {
                            "sphere-item empty"
                        };
                        view! { <span class=cls aria-hidden="true"></span> }
                    })
                    .collect_view()}
            </div>
            <span class="rating-bar-num">{format!("{formatted} / 5")}</span>
        </div>
    }
}

#[cfg(target_arch = "wasm32")]
fn read_image_file(
    file: web_sys::File,
    target: RwSignal<Option<String>>,
    on_notify: Callback<(String, bool)>,
) {
    use wasm_bindgen::JsCast;
    use wasm_bindgen::closure::Closure;

    const MAX_BYTES: f64 = 30.0 * 1024.0 * 1024.0;
    if file.size() > MAX_BYTES {
        on_notify.run(("이미지는 30MB 이하만 등록할 수 있습니다.".to_string(), true));
        return;
    }

    let Ok(reader) = web_sys::FileReader::new() else {
        on_notify.run(("이미지 파일을 읽을 수 없습니다.".to_string(), true));
        return;
    };

    let reader_for_cb = reader.clone();
    let onload = Closure::once(Box::new(move |_ev: web_sys::Event| {
        if let Ok(result) = reader_for_cb.result()
            && let Some(data_url) = result.as_string()
        {
            target.set(Some(data_url));
            on_notify.run(("제품 이미지를 추가했습니다.".to_string(), false));
        }
    }) as Box<dyn FnOnce(web_sys::Event)>);

    reader.set_onload(Some(onload.as_ref().unchecked_ref()));
    onload.forget();

    let blob: &web_sys::Blob = file.as_ref();
    if reader.read_as_data_url(blob).is_err() {
        on_notify.run(("이미지를 Data URL로 변환하지 못했습니다.".to_string(), true));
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_click_input_allows_one_decimal_and_enforces_min() {
        assert_eq!(parse_click_input("24.5", 0.0), Some(24.5));
        assert_eq!(parse_click_input(" 24. ", 0.0), Some(24.0));
        assert_eq!(parse_click_input("0", 0.0), Some(0.0));
        assert_eq!(parse_click_input("0.9", 1.0), None);
        assert_eq!(parse_click_input("24.55", 0.0), None);
        assert_eq!(parse_click_input("", 0.0), None);
        assert_eq!(parse_click_input("-1", 0.0), None);
    }
}
