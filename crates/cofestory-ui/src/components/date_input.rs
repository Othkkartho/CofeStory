use chrono::{Datelike, NaiveDate};
use leptos::prelude::*;

fn only_digits(raw: &str, max_len: usize) -> String {
    raw.chars()
        .filter(|c| c.is_ascii_digit())
        .take(max_len)
        .collect()
}

fn days_in_month(year: Option<i32>, month: Option<u32>) -> u32 {
    match (year, month) {
        (Some(y), Some(m)) if (1..=12).contains(&m) => {
            let (ny, nm) = if m == 12 { (y + 1, 1) } else { (y, m + 1) };
            NaiveDate::from_ymd_opt(ny, nm, 1)
                .and_then(|d| d.pred_opt())
                .map(|d| d.day0() + 1)
                .unwrap_or(31)
        }
        (_, Some(2)) => 29,
        (_, Some(4 | 6 | 9 | 11)) => 30,
        _ => 31,
    }
}

fn split_iso_date(raw: &str) -> (String, String, String) {
    let trimmed = raw.trim();
    if let Ok(d) = NaiveDate::parse_from_str(trimmed, "%Y-%m-%d") {
        (
            format!("{:04}", d.format("%Y")),
            format!("{:02}", d.format("%m")),
            format!("{:02}", d.format("%d")),
        )
    } else if trimmed.is_empty() {
        (String::new(), String::new(), String::new())
    } else {
        let mut parts = trimmed.split('-');
        (
            only_digits(parts.next().unwrap_or(""), 4),
            only_digits(parts.next().unwrap_or(""), 2),
            only_digits(parts.next().unwrap_or(""), 2),
        )
    }
}

fn parse_pasted_date(raw: &str) -> Option<(String, String, String)> {
    let cleaned: String = raw
        .trim()
        .chars()
        .map(|c| match c {
            '/' | '.' | ' ' => '-',
            other => other,
        })
        .collect();
    if let Some((y, rest)) = cleaned.split_once('-')
        && let Some((m, d)) = rest.split_once('-')
    {
        let yd = only_digits(y, 4);
        let md = only_digits(m, 2);
        let dd = only_digits(d, 2);
        if yd.len() == 4 && !md.is_empty() && !dd.is_empty() {
            return Some((
                yd,
                format!("{:02}", md.parse::<u32>().ok()?.clamp(1, 12)),
                format!("{:02}", dd.parse::<u32>().ok()?.clamp(1, 31)),
            ));
        }
    }
    let digits = only_digits(raw, 8);
    if digits.len() == 8 {
        let y = &digits[0..4];
        let m = digits[4..6].parse::<u32>().ok()?.clamp(1, 12);
        let d = digits[6..8].parse::<u32>().ok()?.clamp(1, 31);
        return Some((y.to_string(), format!("{m:02}"), format!("{d:02}")));
    }
    None
}

#[cfg(target_arch = "wasm32")]
fn focus_and_select(el: Option<web_sys::HtmlInputElement>) {
    if let Some(input) = el {
        let _ = input.focus();
        input.select();
    }
}

#[cfg(not(target_arch = "wasm32"))]
fn focus_and_select(_el: Option<web_sys::HtmlInputElement>) {}

#[cfg(target_arch = "wasm32")]
fn caret_at_end(input: &web_sys::HtmlInputElement) -> bool {
    let len = input.value().chars().count() as u32;
    input.selection_start().ok().flatten().unwrap_or(len) >= len
        && input.selection_end().ok().flatten().unwrap_or(len) >= len
}

#[cfg(target_arch = "wasm32")]
fn caret_at_start(input: &web_sys::HtmlInputElement) -> bool {
    input.selection_start().ok().flatten().unwrap_or(0) == 0
        && input.selection_end().ok().flatten().unwrap_or(0) == 0
}

#[cfg(target_arch = "wasm32")]
fn open_native_picker(el: Option<web_sys::HtmlInputElement>) {
    let Some(input) = el else {
        return;
    };
    let val = js_sys::Reflect::get(&input, &wasm_bindgen::JsValue::from_str("showPicker"));
    if let Ok(func_val) = val
        && let Some(func) = wasm_bindgen::JsCast::dyn_ref::<js_sys::Function>(&func_val)
        && func.call0(&input).is_ok()
    {
        return;
    }
    let _ = input.focus();
    input.click();
}

#[cfg(not(target_arch = "wasm32"))]
fn open_native_picker(_el: Option<web_sys::HtmlInputElement>) {}

/// Segmented `YYYY-MM-DD` date input with automatic `Year -> Month -> Day` focus advance,
/// natural `Tab` order, paste support, and an optional native calendar picker button.
#[component]
pub fn DateInput(
    id: &'static str,
    value: RwSignal<String>,
    #[prop(default = false)] required: bool,
    #[prop(default = "날짜")] aria_label: &'static str,
) -> impl IntoView {
    let (init_y, init_m, init_d) = split_iso_date(&value.get_untracked());
    let year = RwSignal::new(init_y);
    let month = RwSignal::new(init_m);
    let day = RwSignal::new(init_d);
    let last_emitted = RwSignal::new(value.get_untracked());

    let year_ref = NodeRef::<leptos::html::Input>::new();
    let month_ref = NodeRef::<leptos::html::Input>::new();
    let day_ref = NodeRef::<leptos::html::Input>::new();
    let picker_ref = NodeRef::<leptos::html::Input>::new();

    // Sync external value changes (reset, edit, template load) into segments.
    Effect::new(move |_| {
        let external = value.get();
        if external == last_emitted.get_untracked() {
            return;
        }
        let (ny, nm, nd) = split_iso_date(&external);
        year.set(ny);
        month.set(nm);
        day.set(nd);
        last_emitted.set(external);
    });

    let emit_value = move || {
        let ys = year.get_untracked();
        let ms = month.get_untracked();
        let ds = day.get_untracked();

        if ys.is_empty() && ms.is_empty() && ds.is_empty() {
            last_emitted.set(String::new());
            value.set(String::new());
            return;
        }

        if ys.len() == 4
            && !ms.is_empty()
            && !ds.is_empty()
            && let (Ok(yv), Ok(mv), Ok(dv)) =
                (ys.parse::<i32>(), ms.parse::<u32>(), ds.parse::<u32>())
            && let Some(date) = NaiveDate::from_ymd_opt(yv, mv, dv)
        {
            let formatted = date.format("%Y-%m-%d").to_string();
            last_emitted.set(formatted.clone());
            value.set(formatted);
        } else {
            last_emitted.set(String::new());
            value.set(String::new());
        }
    };

    let clear_all = move |_| {
        year.set(String::new());
        month.set(String::new());
        day.set(String::new());
        last_emitted.set(String::new());
        value.set(String::new());
        focus_and_select(year_ref.get_untracked());
    };

    let on_paste_full = move |ev: web_sys::ClipboardEvent| {
        if let Some(dt) = ev.clipboard_data()
            && let Ok(text) = dt.get_data("text")
            && let Some((py, pm, pd)) = parse_pasted_date(&text)
        {
            ev.prevent_default();
            year.set(py);
            month.set(pm);
            day.set(pd);
            emit_value();
            focus_and_select(day_ref.get_untracked());
        }
    };

    let has_any = Memo::new(move |_| {
        !year.get().is_empty() || !month.get().is_empty() || !day.get().is_empty()
    });

    let year_id = id;
    let month_id = format!("{id}-month");
    let day_id = format!("{id}-day");

    view! {
        <div class="date-input-box" role="group" aria-label=aria_label>
            <input
                node_ref=year_ref
                id=year_id
                type="text"
                class="date-seg date-seg-year"
                inputmode="numeric"
                maxlength="4"
                placeholder="YYYY"
                autocomplete="off"
                autocapitalize="none"
                spellcheck="false"
                aria-label=format!("{aria_label} 년")
                required=required
                prop:value=move || year.get()
                on:paste=on_paste_full
                on:input=move |ev| {
                    let digits = only_digits(&event_target_value(&ev), 4);
                    let advance = digits.len() == 4;
                    year.set(digits);
                    emit_value();
                    if advance {
                        focus_and_select(month_ref.get_untracked());
                    }
                }
                on:keydown=move |ev| {
                    #[cfg(target_arch = "wasm32")]
                    if ev.key() == "ArrowRight"
                        && let Some(el) = year_ref.get_untracked()
                        && caret_at_end(&el)
                    {
                        ev.prevent_default();
                        focus_and_select(month_ref.get_untracked());
                    }
                    #[cfg(not(target_arch = "wasm32"))]
                    let _ = ev;
                }
            />
            <span class="date-sep" aria-hidden="true">"-"</span>
            <input
                node_ref=month_ref
                id=month_id
                type="text"
                class="date-seg date-seg-short"
                inputmode="numeric"
                maxlength="2"
                placeholder="MM"
                autocomplete="off"
                autocapitalize="none"
                spellcheck="false"
                aria-label=format!("{aria_label} 월")
                prop:value=move || month.get()
                on:paste=on_paste_full
                on:input=move |ev| {
                    let mut digits = only_digits(&event_target_value(&ev), 2);
                    let mut advance = false;
                    if digits.len() == 1 {
                        if let Ok(m) = digits.parse::<u32>()
                            && (2..=9).contains(&m)
                        {
                            digits = format!("0{m}");
                            advance = true;
                        }
                    } else if digits.len() == 2 {
                        if let Ok(m) = digits.parse::<u32>() {
                            let clamped = m.clamp(1, 12);
                            digits = format!("{clamped:02}");
                        }
                        advance = true;
                    }
                    month.set(digits);
                    // Clamp day if existing day exceeds new month's max.
                    let max_d = days_in_month(
                        year.get_untracked().parse::<i32>().ok(),
                        month.get_untracked().parse::<u32>().ok(),
                    );
                    if let Ok(d) = day.get_untracked().parse::<u32>()
                        && d > max_d
                    {
                        day.set(format!("{max_d:02}"));
                    }
                    emit_value();
                    if advance {
                        focus_and_select(day_ref.get_untracked());
                    }
                }
                on:blur=move |_| {
                    let cur = month.get_untracked();
                    if cur.len() == 1 {
                        match cur.parse::<u32>() {
                            Ok(0) => month.set(String::new()),
                            Ok(m) => month.set(format!("{m:02}")),
                            Err(_) => {}
                        }
                        emit_value();
                    }
                }
                on:keydown=move |ev| {
                    #[cfg(target_arch = "wasm32")]
                    match ev.key().as_str() {
                        "Backspace" if month.get_untracked().is_empty() => {
                            ev.prevent_default();
                            focus_and_select(year_ref.get_untracked());
                        }
                        "ArrowLeft" => {
                            if let Some(el) = month_ref.get_untracked()
                                && caret_at_start(&el)
                            {
                                ev.prevent_default();
                                focus_and_select(year_ref.get_untracked());
                            }
                        }
                        "ArrowRight" => {
                            if let Some(el) = month_ref.get_untracked()
                                && caret_at_end(&el)
                            {
                                ev.prevent_default();
                                focus_and_select(day_ref.get_untracked());
                            }
                        }
                        _ => {}
                    }
                    #[cfg(not(target_arch = "wasm32"))]
                    let _ = ev;
                }
            />
            <span class="date-sep" aria-hidden="true">"-"</span>
            <input
                node_ref=day_ref
                id=day_id
                type="text"
                class="date-seg date-seg-short"
                inputmode="numeric"
                maxlength="2"
                placeholder="DD"
                autocomplete="off"
                autocapitalize="none"
                spellcheck="false"
                aria-label=format!("{aria_label} 일")
                prop:value=move || day.get()
                on:paste=on_paste_full
                on:input=move |ev| {
                    let mut digits = only_digits(&event_target_value(&ev), 2);
                    let max_d = days_in_month(
                        year.get_untracked().parse::<i32>().ok(),
                        month.get_untracked().parse::<u32>().ok(),
                    );
                    if digits.len() == 2
                        && let Ok(d) = digits.parse::<u32>()
                    {
                        digits = format!("{:02}", d.clamp(1, max_d));
                    }
                    day.set(digits);
                    emit_value();
                }
                on:blur=move |_| {
                    let cur = day.get_untracked();
                    if cur.len() == 1 {
                        match cur.parse::<u32>() {
                            Ok(0) => day.set(String::new()),
                            Ok(d) => day.set(format!("{d:02}")),
                            Err(_) => {}
                        }
                        emit_value();
                    }
                }
                on:keydown=move |ev| {
                    #[cfg(target_arch = "wasm32")]
                    match ev.key().as_str() {
                        "Backspace" if day.get_untracked().is_empty() => {
                            ev.prevent_default();
                            focus_and_select(month_ref.get_untracked());
                        }
                        "ArrowLeft" => {
                            if let Some(el) = day_ref.get_untracked()
                                && caret_at_start(&el)
                            {
                                ev.prevent_default();
                                focus_and_select(month_ref.get_untracked());
                            }
                        }
                        _ => {}
                    }
                    #[cfg(not(target_arch = "wasm32"))]
                    let _ = ev;
                }
            />

            <Show when=move || has_any.get()>
                <button
                    type="button"
                    class="date-action-btn"
                    tabindex="-1"
                    aria-label="날짜 지우기"
                    on:click=clear_all
                >
                    "×"
                </button>
            </Show>

            <button
                type="button"
                class="date-action-btn"
                tabindex="-1"
                aria-label="달력에서 날짜 선택"
                title="달력에서 날짜 선택"
                on:click=move |_| open_native_picker(picker_ref.get_untracked())
            >
                <svg viewBox="0 0 20 20" width="16" height="16" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
                    <rect x="3" y="4" width="14" height="13" rx="2"></rect>
                    <line x1="3" y1="8.5" x2="17" y2="8.5"></line>
                    <line x1="7" y1="2.5" x2="7" y2="5.5"></line>
                    <line x1="13" y1="2.5" x2="13" y2="5.5"></line>
                </svg>
            </button>

            <input
                node_ref=picker_ref
                type="date"
                class="date-native-proxy"
                tabindex="-1"
                aria-hidden="true"
                autocomplete="off"
                prop:value=move || value.get()
                on:change=move |ev| {
                    let picked = event_target_value(&ev);
                    let (py, pm, pd) = split_iso_date(&picked);
                    year.set(py);
                    month.set(pm);
                    day.set(pd);
                    last_emitted.set(picked.clone());
                    value.set(picked);
                }
            />
        </div>
    }
}
