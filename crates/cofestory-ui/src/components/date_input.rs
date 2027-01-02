use chrono::{Datelike, Days, NaiveDate};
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

/// Inclusive year range reachable from the calendar popover.
const MIN_YEAR: i32 = 1900;
const MAX_YEAR: i32 = 2100;

/// Popover size in CSS pixels; keep in sync with `.date-cal-popover` in `main.css`.
const POPOVER_WIDTH: f64 = 288.0;
const POPOVER_HEIGHT: f64 = 344.0;
const POPOVER_GAP: f64 = 6.0;
const VIEWPORT_MARGIN: f64 = 8.0;

/// Returns today's calendar date in the user's local timezone.
fn today_local_date() -> NaiveDate {
    #[cfg(target_arch = "wasm32")]
    {
        let now = js_sys::Date::new_0();
        NaiveDate::from_ymd_opt(
            now.get_full_year() as i32,
            now.get_month() + 1,
            now.get_date(),
        )
        .or_else(|| NaiveDate::from_ymd_opt(2026, 1, 1))
        .unwrap_or_default()
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        chrono::Local::now().date_naive()
    }
}

/// Moves a `(year, month)` pair by `delta` months, clamped to `MIN_YEAR-01..=MAX_YEAR-12`.
fn shift_month(year: i32, month: u32, delta: i32) -> (i32, u32) {
    let month0 = month.clamp(1, 12) as i32 - 1;
    let total = (year.clamp(MIN_YEAR, MAX_YEAR) * 12 + month0)
        .saturating_add(delta)
        .clamp(MIN_YEAR * 12, MAX_YEAR * 12 + 11);
    (total / 12, (total % 12) as u32 + 1)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct CalendarCell {
    date: NaiveDate,
    day: u32,
    in_current_month: bool,
}

/// Builds a Sunday-first month grid padded with adjacent-month days to whole weeks.
/// Returns an empty grid for an invalid month.
fn build_calendar_grid(year: i32, month: u32) -> Vec<CalendarCell> {
    let Some(first) = NaiveDate::from_ymd_opt(year, month, 1) else {
        return Vec::new();
    };
    let lead = first.weekday().num_days_from_sunday();
    let Some(start) = first.checked_sub_days(Days::new(u64::from(lead))) else {
        return Vec::new();
    };
    let cell_count = (lead + days_in_month(Some(year), Some(month))).div_ceil(7) * 7;
    start
        .iter_days()
        .take(cell_count as usize)
        .map(|date| CalendarCell {
            date,
            day: date.day(),
            in_current_month: date.year() == year && date.month() == month,
        })
        .collect()
}

/// Computes the popover's `(top, left)` viewport position: below the input when it fits,
/// otherwise above, always kept inside the viewport margins.
fn popover_position(
    rect_top: f64,
    rect_bottom: f64,
    rect_left: f64,
    viewport_width: f64,
    viewport_height: f64,
) -> (f64, f64) {
    let width = POPOVER_WIDTH.min(viewport_width - 2.0 * VIEWPORT_MARGIN);
    let height = POPOVER_HEIGHT.min(viewport_height - 2.0 * VIEWPORT_MARGIN);
    let max_left = (viewport_width - width - VIEWPORT_MARGIN).max(VIEWPORT_MARGIN);
    let max_top = (viewport_height - height - VIEWPORT_MARGIN).max(VIEWPORT_MARGIN);

    let below = rect_bottom + POPOVER_GAP;
    let top = if below > max_top {
        rect_top - height - POPOVER_GAP
    } else {
        below
    };
    (
        top.clamp(VIEWPORT_MARGIN, max_top),
        rect_left.clamp(VIEWPORT_MARGIN, max_left),
    )
}

/// Segmented `YYYY-MM-DD` date input with automatic `Year -> Month -> Day` focus advance,
/// natural `Tab` order, paste support, and a built-in calendar popover.
///
/// The popover is custom because Safari does not open the picker of a hidden native date input.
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
    let box_ref = NodeRef::<leptos::html::Div>::new();
    let trigger_ref = NodeRef::<leptos::html::Button>::new();
    let popover_ref = NodeRef::<leptos::html::Div>::new();

    let calendar_open = RwSignal::new(false);
    let view_year = RwSignal::new(MIN_YEAR);
    let view_month = RwSignal::new(1_u32);
    let pop_top = RwSignal::new(0.0_f64);
    let pop_left = RwSignal::new(0.0_f64);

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

    let clear_date = move || {
        year.set(String::new());
        month.set(String::new());
        day.set(String::new());
        last_emitted.set(String::new());
        value.set(String::new());
    };

    let clear_all = move |_| {
        clear_date();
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

    let selected_date =
        Memo::new(move |_| NaiveDate::parse_from_str(value.get().trim(), "%Y-%m-%d").ok());

    // Only changes when the viewed year leaves the default window, so the options stay stable.
    let year_range = Memo::new(move |_| {
        let today_year = today_local_date().year();
        let viewed = view_year.get();
        (
            (today_year - 10).min(viewed - 5).max(MIN_YEAR),
            (today_year + 5).max(viewed + 5).min(MAX_YEAR),
        )
    });

    let reposition = move || {
        let Some(anchor) = box_ref.get_untracked() else {
            return;
        };
        let win = window();
        let (Some(vw), Some(vh)) = (
            win.inner_width().ok().and_then(|v| v.as_f64()),
            win.inner_height().ok().and_then(|v| v.as_f64()),
        ) else {
            return;
        };
        let rect = anchor.get_bounding_client_rect();
        let (top, left) = popover_position(rect.top(), rect.bottom(), rect.left(), vw, vh);
        pop_top.set(top);
        pop_left.set(left);
    };

    // Closing removes the focused popover from the DOM, so hand focus back to the trigger.
    let close_calendar = move || {
        calendar_open.set(false);
        if let Some(trigger) = trigger_ref.get_untracked() {
            let _ = trigger.focus();
        }
    };

    let open_calendar = move || {
        let shown = selected_date
            .get_untracked()
            .filter(|d| (MIN_YEAR..=MAX_YEAR).contains(&d.year()))
            .unwrap_or_else(today_local_date);
        view_year.set(shown.year());
        view_month.set(shown.month());
        reposition();
        calendar_open.set(true);
        request_animation_frame(move || {
            if let Some(popover) = popover_ref.try_get_untracked().flatten() {
                let _ = popover.focus();
            }
        });
    };

    let apply_picked_date = move |date: NaiveDate| {
        let formatted = date.format("%Y-%m-%d").to_string();
        let (py, pm, pd) = split_iso_date(&formatted);
        year.set(py);
        month.set(pm);
        day.set(pd);
        last_emitted.set(formatted.clone());
        value.set(formatted);
        close_calendar();
    };

    let go_month = move |delta: i32| {
        let (y, m) = shift_month(view_year.get_untracked(), view_month.get_untracked(), delta);
        view_year.set(y);
        view_month.set(m);
    };

    // `prevent_default` keeps a surrounding modal `<dialog>` from also closing on Escape.
    let close_on_escape = move |ev: web_sys::KeyboardEvent| {
        if ev.key() == "Escape" && calendar_open.get_untracked() {
            ev.prevent_default();
            ev.stop_propagation();
            close_calendar();
        }
    };

    // Covers Escape while focus is outside the popover (Safari does not focus clicked buttons).
    let on_window_keydown = window_event_listener(leptos::ev::keydown, close_on_escape);
    let reposition_if_open = move || {
        if calendar_open.get_untracked() {
            reposition();
        }
    };
    let on_resize = window_event_listener(leptos::ev::resize, move |_| reposition_if_open());
    let on_scroll = window_event_listener(leptos::ev::scroll, move |_| reposition_if_open());
    on_cleanup(move || {
        on_window_keydown.remove();
        on_resize.remove();
        on_scroll.remove();
    });

    let year_id = id;
    let month_id = format!("{id}-month");
    let day_id = format!("{id}-day");

    view! {
        <div node_ref=box_ref class="date-input-box" role="group" aria-label=aria_label>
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
                node_ref=trigger_ref
                type="button"
                class="date-action-btn"
                tabindex="-1"
                aria-haspopup="dialog"
                aria-expanded=move || if calendar_open.get() { "true" } else { "false" }
                aria-label="달력에서 날짜 선택"
                title="달력에서 날짜 선택"
                on:click=move |ev| {
                    ev.prevent_default();
                    ev.stop_propagation();
                    if calendar_open.get_untracked() {
                        close_calendar();
                    } else {
                        open_calendar();
                    }
                }
            >
                <svg viewBox="0 0 20 20" width="16" height="16" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
                    <rect x="3" y="4" width="14" height="13" rx="2"></rect>
                    <line x1="3" y1="8.5" x2="17" y2="8.5"></line>
                    <line x1="7" y1="2.5" x2="7" y2="5.5"></line>
                    <line x1="13" y1="2.5" x2="13" y2="5.5"></line>
                </svg>
            </button>

            <Show when=move || calendar_open.get()>
                <div
                    class="date-cal-backdrop"
                    on:click=move |ev| {
                        ev.prevent_default();
                        ev.stop_propagation();
                        close_calendar();
                    }
                ></div>
                <div
                    node_ref=popover_ref
                    class="date-cal-popover"
                    role="dialog"
                    aria-modal="false"
                    aria-label=format!("{aria_label} 달력")
                    tabindex="-1"
                    style=move || format!("top: {:.1}px; left: {:.1}px;", pop_top.get(), pop_left.get())
                    on:click=move |ev| ev.stop_propagation()
                    on:keydown=close_on_escape
                >
                    <div class="date-cal-header">
                        <button
                            type="button"
                            class="date-cal-nav-btn"
                            aria-label="이전 달"
                            on:click=move |_| go_month(-1)
                        >
                            "‹"
                        </button>
                        <div class="date-cal-ym">
                            <select
                                class="date-cal-select"
                                aria-label="연도 선택"
                                on:change=move |ev| {
                                    if let Ok(y) = event_target_value(&ev).parse::<i32>() {
                                        view_year.set(y.clamp(MIN_YEAR, MAX_YEAR));
                                    }
                                }
                            >
                                {move || {
                                    let (from, to) = year_range.get();
                                    (from..=to)
                                        .map(|y| view! {
                                            <option value=y.to_string() prop:selected=move || view_year.get() == y>
                                                {format!("{y}년")}
                                            </option>
                                        })
                                        .collect_view()
                                }}
                            </select>
                            <select
                                class="date-cal-select"
                                aria-label="월 선택"
                                on:change=move |ev| {
                                    if let Ok(m) = event_target_value(&ev).parse::<u32>() {
                                        view_month.set(m.clamp(1, 12));
                                    }
                                }
                            >
                                {(1..=12_u32)
                                    .map(|m| view! {
                                        <option value=m.to_string() prop:selected=move || view_month.get() == m>
                                            {format!("{m}월")}
                                        </option>
                                    })
                                    .collect_view()}
                            </select>
                        </div>
                        <button
                            type="button"
                            class="date-cal-nav-btn"
                            aria-label="다음 달"
                            on:click=move |_| go_month(1)
                        >
                            "›"
                        </button>
                    </div>

                    <div class="date-cal-weekdays" aria-hidden="true">
                        <span class="sun">"일"</span>
                        <span>"월"</span>
                        <span>"화"</span>
                        <span>"수"</span>
                        <span>"목"</span>
                        <span>"금"</span>
                        <span class="sat">"토"</span>
                    </div>

                    <div class="date-cal-grid">
                        {move || {
                            let today = today_local_date();
                            build_calendar_grid(view_year.get(), view_month.get())
                                .into_iter()
                                .map(|cell| {
                                    let is_selected = move || selected_date.get() == Some(cell.date);
                                    view! {
                                        <button
                                            type="button"
                                            class="date-cal-day"
                                            class:outside=!cell.in_current_month
                                            class:today=cell.date == today
                                            class:selected=is_selected
                                            aria-label=cell.date.format("%Y-%m-%d").to_string()
                                            aria-pressed=move || if is_selected() { "true" } else { "false" }
                                            on:click=move |_| apply_picked_date(cell.date)
                                        >
                                            {cell.day}
                                        </button>
                                    }
                                })
                                .collect_view()
                        }}
                    </div>

                    <div class="date-cal-footer">
                        <button
                            type="button"
                            class="date-cal-footer-btn"
                            on:click=move |_| apply_picked_date(today_local_date())
                        >
                            "오늘"
                        </button>
                        <button
                            type="button"
                            class="date-cal-footer-btn"
                            on:click=move |_| {
                                clear_date();
                                close_calendar();
                            }
                        >
                            "지우기"
                        </button>
                        <button
                            type="button"
                            class="date-cal-footer-btn"
                            on:click=move |_| close_calendar()
                        >
                            "닫기"
                        </button>
                    </div>
                </div>
            </Show>
        </div>
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parts(y: &str, m: &str, d: &str) -> (String, String, String) {
        (y.to_string(), m.to_string(), d.to_string())
    }

    fn assert_full_month(year: i32, month: u32, days: u32, cells: usize) {
        let grid = build_calendar_grid(year, month);
        assert_eq!(grid.len(), cells);
        assert_eq!(grid.len() % 7, 0);
        for week in grid.chunks(7) {
            assert_eq!(week[0].date.weekday(), chrono::Weekday::Sun);
        }
        assert!(
            grid.windows(2)
                .all(|w| w[0].date.succ_opt() == Some(w[1].date))
        );
        assert!(grid.iter().all(|c| c.day == c.date.day()));
        let in_month: Vec<u32> = grid
            .iter()
            .filter(|c| c.in_current_month)
            .map(|c| c.day)
            .collect();
        assert_eq!(in_month, (1..=days).collect::<Vec<_>>());
    }

    #[test]
    fn shift_month_rolls_over_years() {
        assert_eq!(shift_month(2027, 1, -1), (2026, 12));
        assert_eq!(shift_month(2027, 12, 1), (2028, 1));
        assert_eq!(shift_month(2027, 6, 1), (2027, 7));
        assert_eq!(shift_month(2027, 3, -15), (2025, 12));
    }

    #[test]
    fn shift_month_clamps_to_supported_years() {
        assert_eq!(shift_month(1900, 1, -1), (1900, 1));
        assert_eq!(shift_month(2100, 12, 1), (2100, 12));
        assert_eq!(shift_month(2027, 1, i32::MAX), (2100, 12));
        assert_eq!(shift_month(2027, 1, i32::MIN), (1900, 1));
    }

    #[test]
    fn calendar_grid_covers_whole_weeks() {
        assert_full_month(2024, 2, 29, 35);
        assert_full_month(2027, 2, 28, 35);
        // Starts on Sunday with 28 days, and a 31-day month starting on Friday.
        assert_full_month(2026, 2, 28, 28);
        assert_full_month(2027, 1, 31, 42);
    }

    #[test]
    fn calendar_grid_marks_adjacent_month_days() {
        let grid = build_calendar_grid(2027, 1);
        assert_eq!(grid[0].date, NaiveDate::from_ymd_opt(2026, 12, 27).unwrap());
        assert!(!grid[0].in_current_month);
        assert_eq!(grid[41].date, NaiveDate::from_ymd_opt(2027, 2, 6).unwrap());
        assert!(!grid[41].in_current_month);
    }

    #[test]
    fn calendar_grid_is_empty_for_invalid_month() {
        assert!(build_calendar_grid(2027, 0).is_empty());
        assert!(build_calendar_grid(2027, 13).is_empty());
    }

    #[test]
    fn popover_prefers_below_then_flips_above() {
        assert_eq!(
            popover_position(100.0, 148.0, 200.0, 1280.0, 800.0),
            (154.0, 200.0)
        );
        assert_eq!(
            popover_position(700.0, 748.0, 200.0, 1280.0, 800.0),
            (350.0, 200.0)
        );
    }

    #[test]
    fn popover_stays_inside_small_viewports() {
        // Right edge on a phone, then a viewport smaller than the popover itself.
        assert_eq!(
            popover_position(100.0, 148.0, 300.0, 375.0, 667.0),
            (154.0, 79.0)
        );
        assert_eq!(
            popover_position(100.0, 148.0, 50.0, 260.0, 300.0),
            (8.0, 8.0)
        );
    }

    #[test]
    fn split_iso_date_handles_full_partial_and_empty() {
        assert_eq!(split_iso_date("2027-01-15"), parts("2027", "01", "15"));
        assert_eq!(split_iso_date(" 2027-01-15 "), parts("2027", "01", "15"));
        assert_eq!(split_iso_date("2027-1"), parts("2027", "1", ""));
        assert_eq!(split_iso_date(""), parts("", "", ""));
    }

    #[test]
    fn parse_pasted_date_accepts_common_formats() {
        let expected = Some(parts("2027", "01", "05"));
        for raw in ["2027-01-05", "2027/1/5", "2027.01.05", "20270105"] {
            assert_eq!(parse_pasted_date(raw), expected, "{raw}");
        }
        assert_eq!(
            parse_pasted_date("2027-13-40"),
            Some(parts("2027", "12", "31"))
        );
        assert_eq!(parse_pasted_date("hello"), None);
        assert_eq!(parse_pasted_date("2027-01"), None);
    }
}
