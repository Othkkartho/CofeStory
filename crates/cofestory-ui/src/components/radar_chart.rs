use std::f64::consts::PI;

use cofestory_core::CuppingScores;
use leptos::prelude::*;

/// Pure 5-axis SVG pentagon radar chart visualizing 아로마, 산미, 단맛, 쓴맛, 바디감(무게감) (`1.0..=5.0`).
#[component]
pub fn RadarChart(scores: CuppingScores) -> impl IntoView {
    let cx = 140.0_f64;
    let cy = 118.0_f64;
    let radius = 62.0_f64;
    let axes = scores.as_taste_axes();
    let count = axes.len();

    let ring_points = |level: f64| -> String {
        let r = radius * (level / 5.0);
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
            let clamped = val.clamp(0.0, 5.0);
            let r = radius * (clamped / 5.0);
            (cx + r * angle.cos(), cy + r * angle.sin())
        })
        .collect();

    let data_polygon = data_coords
        .iter()
        .map(|(x, y)| format!("{x:.1},{y:.1}"))
        .collect::<Vec<_>>()
        .join(" ");

    let aria_summary = format!(
        "종합 {:.1}점, 아로마 {:.1}, 산미 {:.1}, 단맛 {:.1}, 쓴맛 {:.1}, 바디감(무게감) {:.1}",
        scores.overall_score,
        scores.aroma,
        scores.acidity,
        scores.sweetness,
        scores.bitterness,
        scores.body
    );

    view! {
        <div class="radar-wrap stack" style="gap: 0.35rem; align-items: center;">
            <div class="score-badge-lg">
                <span class="score-badge-value">{format!("{:.1}", scores.overall_score)}</span>
                <span class="score-badge-max">"/ 100"</span>
            </div>
            <svg
                class="radar-svg"
                viewBox="0 0 280 232"
                role="img"
                aria-label=format!("커피 평가 차트: {aria_summary}")
            >
                {(1..=5)
                    .map(|lvl| {
                        let pts = ring_points(f64::from(lvl));
                        view! { <polygon class="radar-grid" points=pts /> }
                    })
                    .collect_view()}

                {(0..count)
                    .map(|i| {
                        let angle = -PI / 2.0 + (2.0 * PI * i as f64 / count as f64);
                        let x2 = cx + radius * angle.cos();
                        let y2 = cy + radius * angle.sin();
                        let lx = cx + (radius + 34.0) * angle.cos();
                        let ly = cy + (radius + 22.0) * angle.sin();
                        let (label, val) = axes[i];
                        view! {
                            <line
                                class="radar-axis"
                                x1=format!("{cx:.1}")
                                y1=format!("{cy:.1}")
                                x2=format!("{x2:.1}")
                                y2=format!("{y2:.1}")
                            />
                            <text
                                class="radar-label"
                                x=format!("{lx:.1}")
                                y=format!("{ly:.1}")
                                text-anchor="middle"
                                dominant-baseline="middle"
                            >
                                {format!("{label} {val:.1}")}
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
