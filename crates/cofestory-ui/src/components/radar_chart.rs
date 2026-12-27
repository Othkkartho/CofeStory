use std::f64::consts::PI;

use cofestory_core::{CoeScores, CuppingScores, ScoreSystem};
use leptos::prelude::*;

/// Pure SVG radar chart supporting both:
/// - Standard 5-axis pentagon (`1.0..=5.0`, manual 100-pt overall score)
/// - CoE 8-axis octagon (`0.0..=8.0`, auto-computed `36 + sum` overall score)
#[component]
pub fn RadarChart(scores: CuppingScores) -> impl IntoView {
    match scores.system {
        ScoreSystem::Coe => {
            let coe = scores.coe.unwrap_or_default();
            render_radar_svg(
                coe.total_score(),
                Some("CoE"),
                coe.as_axes().to_vec(),
                8.0,
                &[2.0, 4.0, 6.0, 8.0],
                true,
            )
            .into_any()
        }
        ScoreSystem::Standard => render_radar_svg(
            scores.overall_score,
            None,
            scores.as_taste_axes().to_vec(),
            5.0,
            &[1.0, 2.0, 3.0, 4.0, 5.0],
            false,
        )
        .into_any(),
    }
}

fn render_radar_svg(
    overall_score: f64,
    badge_tag: Option<&'static str>,
    axes: Vec<(&'static str, f64)>,
    max_val: f64,
    grid_levels: &[f64],
    is_wide: bool,
) -> impl IntoView {
    let (vb_w, vb_h, cx, cy, radius, label_pad) = if is_wide {
        (
            336.0_f64, 258.0_f64, 168.0_f64, 129.0_f64, 68.0_f64, 16.0_f64,
        )
    } else {
        (
            280.0_f64, 232.0_f64, 140.0_f64, 118.0_f64, 62.0_f64, 18.0_f64,
        )
    };
    let count = axes.len().max(1);

    let ring_points = |level: f64| -> String {
        let r = radius * (level / max_val);
        (0..count)
            .map(|i| {
                let angle = -PI / 2.0 + (2.0 * PI * i as f64 / count as f64);
                let x = cx + r * angle.cos();
                let y = cy + r * angle.sin();
                format!("{x:.1},{y:.1}")
            })
            .collect::<Vec<_>>()
            .join(" ")
    };

    let data_coords: Vec<(f64, f64)> = axes
        .iter()
        .enumerate()
        .map(|(i, (_, val))| {
            let angle = -PI / 2.0 + (2.0 * PI * i as f64 / count as f64);
            let clamped = val.clamp(0.0, max_val);
            let r = radius * (clamped / max_val);
            (cx + r * angle.cos(), cy + r * angle.sin())
        })
        .collect();

    let data_polygon = data_coords
        .iter()
        .map(|(x, y)| format!("{x:.1},{y:.1}"))
        .collect::<Vec<_>>()
        .join(" ");

    let axes_summary = axes
        .iter()
        .map(|(l, v)| format!("{l} {v:.1}"))
        .collect::<Vec<_>>()
        .join(", ");
    let aria_summary = format!("종합 {overall_score:.1}점, {axes_summary}");
    let score_text = if (overall_score - overall_score.round()).abs() < 1e-6 {
        format!("{:.0}", overall_score.round())
    } else {
        format!("{overall_score:.1}")
    };

    // Keep unused import check satisfied on all targets.
    let _ = CoeScores::BASE_SCORE;

    view! {
        <div class="radar-wrap stack" style="gap: 0.35rem; align-items: center;">
            <div class="score-badge-lg">
                {badge_tag.map(|tag| view! {
                    <span class="score-badge-tag">{tag}</span>
                })}
                <span class="score-badge-value">{score_text}</span>
                <span class="score-badge-max">"/ 100"</span>
            </div>
            <svg
                class=if is_wide { "radar-svg radar-svg-coe" } else { "radar-svg" }
                viewBox=format!("0 0 {vb_w:.0} {vb_h:.0}")
                role="img"
                aria-label=format!("브루잉 평가 차트: {aria_summary}")
            >
                {grid_levels
                    .iter()
                    .map(|&lvl| {
                        let pts = ring_points(lvl);
                        view! { <polygon class="radar-grid" points=pts /> }
                    })
                    .collect_view()}

                {(0..count)
                    .map(|i| {
                        let angle = -PI / 2.0 + (2.0 * PI * i as f64 / count as f64);
                        let cos_a = angle.cos();
                        let sin_a = angle.sin();
                        let x2 = cx + radius * cos_a;
                        let y2 = cy + radius * sin_a;
                        let lx = cx + (radius + label_pad) * cos_a;
                        let ly = cy + (radius + label_pad) * sin_a;
                        let anchor = if cos_a.abs() < 0.25 {
                            "middle"
                        } else if cos_a > 0.0 {
                            "start"
                        } else {
                            "end"
                        };
                        let (label, val) = axes[i];
                        let val_txt = if (val - val.round()).abs() < 1e-6 {
                            format!("{:.0}", val.round())
                        } else {
                            format!("{val:.1}")
                        };
                        view! {
                            <line
                                class="radar-axis"
                                x1=format!("{cx:.1}")
                                y1=format!("{cy:.1}")
                                x2=format!("{x2:.1}")
                                y2=format!("{y2:.1}")
                            />
                            <text
                                class=if is_wide { "radar-label radar-label-coe" } else { "radar-label" }
                                x=format!("{lx:.1}")
                                y=format!("{ly:.1}")
                                text-anchor=anchor
                                dominant-baseline="middle"
                            >
                                {format!("{label} {val_txt}")}
                            </text>
                        }
                    })
                    .collect_view()}

                <polygon class="radar-poly" points=data_polygon />

                {data_coords
                    .into_iter()
                    .map(|(x, y)| {
                        view! {
                            <circle
                                class="radar-dot"
                                cx=format!("{x:.1}")
                                cy=format!("{y:.1}")
                                r="3.5"
                            />
                        }
                    })
                    .collect_view()}
            </svg>
        </div>
    }
}
