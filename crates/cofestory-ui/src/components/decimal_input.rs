use leptos::prelude::*;

/// Accessible decimal text input with exact integer-scaled `−` / `+` step buttons
/// and `ArrowUp` / `ArrowDown` stepping.
///
/// Using `type="text" inputmode="decimal"` avoids WebView2/Chromium clearing
/// intermediate states such as `"16."` while typing fractional values.
#[component]
pub fn DecimalInput(
    #[prop(into)] id: String,
    value: RwSignal<String>,
    decimals: u8,
    min: f64,
    #[prop(optional)] max: Option<f64>,
    #[prop(optional)] step_units: Option<i64>,
    #[prop(optional)] required: bool,
    #[prop(optional)] placeholder: &'static str,
    #[prop(optional, into)] aria_describedby: Option<String>,
) -> impl IntoView {
    let unit_step = step_units.unwrap_or(1).max(1);
    let step_label = format_step_label(decimals, unit_step);
    let step_by = move |delta_units: i64| {
        let next = step_decimal_value(
            &value.get_untracked(),
            delta_units.saturating_mul(unit_step),
            decimals,
            min,
            max,
        );
        value.set(next);
    };

    view! {
        <div class="decimal-input-box">
            <input
                id=id
                class="decimal-input-field"
                type="text"
                inputmode="decimal"
                autocomplete="off"
                spellcheck="false"
                required=required
                placeholder=placeholder
                aria-describedby=aria_describedby
                prop:value=move || value.get()
                on:input=move |ev| {
                    let raw = event_target_value(&ev);
                    let cleaned = sanitize_decimal_input(&raw, decimals);
                    if cleaned != raw {
                        #[cfg(target_arch = "wasm32")]
                        {
                            use wasm_bindgen::JsCast;
                            if let Some(target) = ev.target()
                                && let Ok(input) = target.dyn_into::<web_sys::HtmlInputElement>()
                            {
                                input.set_value(&cleaned);
                            }
                        }
                    }
                    value.set(cleaned);
                }
                on:keydown=move |ev| {
                    match ev.key().as_str() {
                        "ArrowUp" => {
                            ev.prevent_default();
                            step_by(1);
                        }
                        "ArrowDown" => {
                            ev.prevent_default();
                            step_by(-1);
                        }
                        _ => {}
                    }
                }
            />
            <div class="decimal-step-group" role="group" aria-label=format!("값 조절 (±{step_label})")>
                <button
                    type="button"
                    class="decimal-step-btn"
                    tabindex="-1"
                    aria-label=format!("{step_label} 감소")
                    on:click=move |_| step_by(-1)
                >
                    "−"
                </button>
                <button
                    type="button"
                    class="decimal-step-btn"
                    tabindex="-1"
                    aria-label=format!("{step_label} 증가")
                    on:click=move |_| step_by(1)
                >
                    "+"
                </button>
            </div>
        </div>
    }
}

/// Sanitizes typed input so only digits, a single `.`, and at most `decimals`
/// fractional digits are retained.
pub fn sanitize_decimal_input(raw: &str, decimals: u8) -> String {
    let max_frac = usize::from(decimals);
    let mut out = String::with_capacity(raw.len());
    let mut seen_dot = false;
    let mut frac_count = 0usize;

    for ch in raw.chars() {
        if ch.is_ascii_digit() {
            if seen_dot {
                if frac_count < max_frac {
                    out.push(ch);
                    frac_count += 1;
                }
            } else {
                out.push(ch);
            }
        } else if (ch == '.' || ch == ',') && !seen_dot && max_frac > 0 {
            if out.is_empty() {
                out.push('0');
            }
            out.push('.');
            seen_dot = true;
        }
    }
    out
}

/// Returns `true` if `raw` parses as a valid non-negative decimal with at most `decimals` places.
pub fn has_valid_decimal_places(raw: &str, decimals: u8) -> bool {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return true;
    }
    let Some((int_part, frac_part)) = trimmed.split_once('.') else {
        return trimmed.chars().all(|c| c.is_ascii_digit());
    };
    if int_part.is_empty() || !int_part.chars().all(|c| c.is_ascii_digit()) {
        return false;
    }
    if !frac_part.chars().all(|c| c.is_ascii_digit()) {
        return false;
    }
    frac_part.len() <= usize::from(decimals)
}

/// Increments or decrements a decimal string using exact integer-scaled arithmetic
/// (zero floating-point drift).
pub fn step_decimal_value(
    current: &str,
    delta_units: i64,
    decimals: u8,
    min: f64,
    max: Option<f64>,
) -> String {
    let scale = 10_i64.pow(u32::from(decimals));
    let scale_f = scale as f64;
    let min_units = (min * scale_f).round() as i64;
    let max_units = max.map(|m| (m * scale_f).round() as i64);

    let trimmed = current.trim();
    let cur_units = if trimmed.is_empty() {
        if delta_units > 0 { 0 } else { min_units }
    } else if let Ok(v) = trimmed.parse::<f64>()
        && v.is_finite()
    {
        (v * scale_f).round() as i64
    } else {
        min_units
    };

    let mut next_units = cur_units.saturating_add(delta_units);
    if next_units < min_units {
        next_units = min_units;
    }
    if let Some(hi) = max_units
        && next_units > hi
    {
        next_units = hi;
    }

    let precision = usize::from(decimals);
    format!("{:.precision$}", next_units as f64 / scale_f)
}

fn format_step_label(decimals: u8, unit_step: i64) -> String {
    let step = unit_step.max(1);
    if decimals == 0 {
        return step.to_string();
    }
    let scale = 10_f64.powi(i32::from(decimals));
    let precision = usize::from(decimals);
    format!("{:.precision$}", step as f64 / scale)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sanitize_keeps_trailing_dot_and_caps_decimals() {
        assert_eq!(sanitize_decimal_input("16.", 1), "16.");
        assert_eq!(sanitize_decimal_input("16.59", 1), "16.5");
        assert_eq!(sanitize_decimal_input("1.389", 2), "1.38");
        assert_eq!(sanitize_decimal_input(".5", 1), "0.5");
        assert_eq!(sanitize_decimal_input("12.3.4", 2), "12.34");
        assert_eq!(sanitize_decimal_input("16,25", 2), "16.25");
        assert_eq!(sanitize_decimal_input("-16a.2", 1), "16.2");
    }

    #[test]
    fn step_uses_exact_scaled_units() {
        assert_eq!(step_decimal_value("16", 1, 1, 0.1, None), "16.1");
        assert_eq!(step_decimal_value("16.0", -1, 1, 0.1, None), "15.9");
        assert_eq!(step_decimal_value("0.1", -1, 1, 0.1, None), "0.1");
        assert_eq!(step_decimal_value("1.39", 1, 2, 0.01, Some(100.0)), "1.40");
        assert_eq!(
            step_decimal_value("100.00", 1, 2, 0.01, Some(100.0)),
            "100.00"
        );
        assert_eq!(step_decimal_value("", 1, 2, 0.01, Some(100.0)), "0.01");
        assert_eq!(step_decimal_value("3", 5, 1, 1.0, Some(5.0)), "3.5");
        assert_eq!(step_decimal_value("3.5", -5, 1, 1.0, Some(5.0)), "3.0");
        assert_eq!(step_decimal_value("", 5, 1, 0.0, Some(8.0)), "0.5");
        assert_eq!(format_step_label(1, 5), "0.5");
        assert_eq!(format_step_label(1, 1), "0.1");
        assert_eq!(format_step_label(2, 1), "0.01");
        assert_eq!(sanitize_decimal_input("4.5", 1), "4.5");
    }

    #[test]
    fn validates_decimal_precision() {
        assert!(has_valid_decimal_places("16", 1));
        assert!(has_valid_decimal_places("16.5", 1));
        assert!(!has_valid_decimal_places("16.55", 1));
        assert!(has_valid_decimal_places("1.38", 2));
        assert!(!has_valid_decimal_places("1.385", 2));
        assert!(has_valid_decimal_places("", 2));
    }
}
