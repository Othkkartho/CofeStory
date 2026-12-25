use std::f64::consts::PI;

use leptos::prelude::*;

/// Authentic SCA / World Coffee Research Coffee Taster's Flavor Wheel taxonomy
/// (9 primary families, 27 subcategories, ~100 descriptors) with Korean + English labels.
#[derive(Clone, Copy)]
struct FlavorCategory {
    name_en: &'static str,
    name_ko: &'static str,
    color: &'static str,
    subcategories: &'static [FlavorSubcategory],
}

#[derive(Clone, Copy)]
struct FlavorSubcategory {
    name_en: &'static str,
    name_ko: &'static str,
    color: &'static str,
    notes: &'static [(&'static str, &'static str)],
}

const FLAVOR_WHEEL: &[FlavorCategory] = &[
    FlavorCategory {
        name_en: "Fruity",
        name_ko: "과일",
        color: "#da1d23",
        subcategories: &[
            FlavorSubcategory {
                name_en: "Berry",
                name_ko: "베리류",
                color: "#dd4c51",
                notes: &[
                    ("Blackberry", "블랙베리"),
                    ("Raspberry", "라즈베리"),
                    ("Blueberry", "블루베리"),
                    ("Strawberry", "딸기"),
                ],
            },
            FlavorSubcategory {
                name_en: "Dried Fruit",
                name_ko: "말린 과일",
                color: "#c94a44",
                notes: &[("Raisin", "건포도"), ("Prune", "프룬")],
            },
            FlavorSubcategory {
                name_en: "Other Fruit",
                name_ko: "기타 과일",
                color: "#e0719c",
                notes: &[
                    ("Coconut", "코코넛"),
                    ("Cherry", "체리"),
                    ("Pomegranate", "석류"),
                    ("Pineapple", "파인애플"),
                    ("Grape", "포도"),
                    ("Apple", "사과"),
                    ("Peach", "복숭아"),
                    ("Pear", "배"),
                ],
            },
            FlavorSubcategory {
                name_en: "Citrus Fruit",
                name_ko: "시트러스",
                color: "#f7a128",
                notes: &[
                    ("Grapefruit", "자몽"),
                    ("Orange", "오렌지"),
                    ("Lemon", "레몬"),
                    ("Lime", "라임"),
                ],
            },
        ],
    },
    FlavorCategory {
        name_en: "Sour / Fermented",
        name_ko: "신맛/발효",
        color: "#ebb40f",
        subcategories: &[
            FlavorSubcategory {
                name_en: "Sour",
                name_ko: "산미 계열",
                color: "#e1c315",
                notes: &[
                    ("Sour Aromatics", "신 향미"),
                    ("Acetic Acid", "아세트산"),
                    ("Butyric Acid", "부티르산"),
                    ("Isovaleric Acid", "이소발레르산"),
                    ("Citric Acid", "구연산"),
                    ("Malic Acid", "사과산"),
                ],
            },
            FlavorSubcategory {
                name_en: "Alcohol / Fermented",
                name_ko: "알코올/발효",
                color: "#b09733",
                notes: &[
                    ("Winey", "와이니"),
                    ("Whiskey", "위스키"),
                    ("Fermented", "발효"),
                    ("Overripe", "과숙"),
                ],
            },
        ],
    },
    FlavorCategory {
        name_en: "Green / Vegetative",
        name_ko: "풀/식물",
        color: "#197a2f",
        subcategories: &[
            FlavorSubcategory {
                name_en: "Olive Oil",
                name_ko: "올리브오일",
                color: "#a2b029",
                notes: &[("Olive Oil", "올리브오일")],
            },
            FlavorSubcategory {
                name_en: "Raw",
                name_ko: "풋내",
                color: "#718933",
                notes: &[("Raw", "풋내")],
            },
            FlavorSubcategory {
                name_en: "Green / Vegetative",
                name_ko: "채소/허브",
                color: "#3aa255",
                notes: &[
                    ("Under-ripe", "덜 익은"),
                    ("Peapod", "완두콩 껍질"),
                    ("Fresh", "신선한 풀"),
                    ("Dark Green", "짙은 녹색"),
                    ("Vegetative", "채소 같은"),
                    ("Hay-like", "건초"),
                    ("Herb-like", "허브"),
                ],
            },
            FlavorSubcategory {
                name_en: "Beany",
                name_ko: "생두/콩",
                color: "#5e9a80",
                notes: &[("Beany", "풋콩")],
            },
        ],
    },
    FlavorCategory {
        name_en: "Other",
        name_ko: "기타",
        color: "#0aa3b5",
        subcategories: &[
            FlavorSubcategory {
                name_en: "Papery / Musty",
                name_ko: "종이/곰팡이",
                color: "#9db2b7",
                notes: &[
                    ("Stale", "묵은"),
                    ("Cardboard", "골판지"),
                    ("Papery", "종이"),
                    ("Woody", "우디"),
                    ("Moldy / Damp", "습한 곰팡이"),
                    ("Musty / Dusty", "먼지"),
                    ("Musty / Earthy", "흙내음"),
                    ("Animalic", "동물성"),
                    ("Meaty Brothy", "고기 육수"),
                    ("Phenolic", "페놀"),
                ],
            },
            FlavorSubcategory {
                name_en: "Chemical",
                name_ko: "화학",
                color: "#76c0cb",
                notes: &[
                    ("Bitter", "쓴"),
                    ("Salty", "짠"),
                    ("Medicinal", "약품"),
                    ("Petroleum", "석유"),
                    ("Skunky", "스컹크"),
                    ("Rubber", "고무"),
                ],
            },
        ],
    },
    FlavorCategory {
        name_en: "Roasted",
        name_ko: "로스팅",
        color: "#c94930",
        subcategories: &[
            FlavorSubcategory {
                name_en: "Pipe Tobacco",
                name_ko: "파이프 담배",
                color: "#caa465",
                notes: &[("Pipe Tobacco", "파이프 담배")],
            },
            FlavorSubcategory {
                name_en: "Tobacco",
                name_ko: "담배",
                color: "#dfbd7e",
                notes: &[("Tobacco", "담배")],
            },
            FlavorSubcategory {
                name_en: "Burnt",
                name_ko: "탄 내",
                color: "#be8663",
                notes: &[
                    ("Acrid", "매캐한"),
                    ("Ashy", "재"),
                    ("Smoky", "스모키"),
                    ("Brown Roast", "강배전 향"),
                ],
            },
            FlavorSubcategory {
                name_en: "Cereal",
                name_ko: "곡물",
                color: "#ddaf61",
                notes: &[("Grain", "곡물"), ("Malt", "몰트")],
            },
        ],
    },
    FlavorCategory {
        name_en: "Spices",
        name_ko: "향신료",
        color: "#ad213e",
        subcategories: &[
            FlavorSubcategory {
                name_en: "Pungent",
                name_ko: "톡 쏘는",
                color: "#794752",
                notes: &[("Pungent", "톡 쏘는")],
            },
            FlavorSubcategory {
                name_en: "Pepper",
                name_ko: "후추",
                color: "#cc3d41",
                notes: &[("Pepper", "후추")],
            },
            FlavorSubcategory {
                name_en: "Brown Spice",
                name_ko: "브라운 스파이스",
                color: "#b14d57",
                notes: &[
                    ("Anise", "아니스"),
                    ("Nutmeg", "육두구"),
                    ("Cinnamon", "시나몬"),
                    ("Clove", "정향"),
                ],
            },
        ],
    },
    FlavorCategory {
        name_en: "Nutty / Cocoa",
        name_ko: "견과/코코아",
        color: "#a87b64",
        subcategories: &[
            FlavorSubcategory {
                name_en: "Nutty",
                name_ko: "견과류",
                color: "#c78869",
                notes: &[
                    ("Peanuts", "땅콩"),
                    ("Hazelnut", "헤이즐넛"),
                    ("Almond", "아몬드"),
                ],
            },
            FlavorSubcategory {
                name_en: "Cocoa",
                name_ko: "코코아",
                color: "#bb764c",
                notes: &[("Chocolate", "초콜릿"), ("Dark Chocolate", "다크 초콜릿")],
            },
        ],
    },
    FlavorCategory {
        name_en: "Sweet",
        name_ko: "단맛",
        color: "#e65832",
        subcategories: &[
            FlavorSubcategory {
                name_en: "Brown Sugar",
                name_ko: "흑설탕",
                color: "#d45a59",
                notes: &[
                    ("Molasses", "당밀"),
                    ("Maple Syrup", "메이플 시럽"),
                    ("Caramelized", "캐러멜"),
                    ("Honey", "꿀"),
                ],
            },
            FlavorSubcategory {
                name_en: "Vanilla",
                name_ko: "바닐라",
                color: "#f89a80",
                notes: &[("Vanilla", "바닐라"), ("Vanillin", "바닐린")],
            },
            FlavorSubcategory {
                name_en: "Overall Sweet",
                name_ko: "전반적 단맛",
                color: "#f37674",
                notes: &[
                    ("Overall Sweet", "은은한 단맛"),
                    ("Sweet Aromatics", "달콤한 향"),
                ],
            },
        ],
    },
    FlavorCategory {
        name_en: "Floral",
        name_ko: "꽃",
        color: "#da0d68",
        subcategories: &[
            FlavorSubcategory {
                name_en: "Black Tea",
                name_ko: "홍차",
                color: "#975e6d",
                notes: &[("Black Tea", "홍차")],
            },
            FlavorSubcategory {
                name_en: "Floral",
                name_ko: "플로럴",
                color: "#e0719c",
                notes: &[
                    ("Chamomile", "캐모마일"),
                    ("Rose", "장미"),
                    ("Jasmine", "자스민"),
                ],
            },
        ],
    },
];

/// Standalone tab showing the full interactive SCA Coffee Taster's Flavor Wheel.
#[component]
pub fn FlavorWheelView(on_notify: Callback<(String, bool)>) -> impl IntoView {
    let selected_notes = RwSignal::new(Vec::<String>::new());

    let toggle_note = Callback::new(move |label: String| {
        selected_notes.update(|list| {
            if let Some(pos) = list.iter().position(|n| n == &label) {
                list.remove(pos);
            } else {
                list.push(label);
            }
        });
    });

    view! {
        <section class="stack">
            <div class="page-header">
                <div>
                    <h1>"플레이버 휠 (Flavor Wheel)"</h1>
                    <p>"SCA / World Coffee Research 기준 3단계 커피 테이스터 플레이버 휠을 탐색하고 향미 노트를 선택하세요."</p>
                </div>
                <a
                    class="btn btn-sm"
                    href="https://notbadcoffee.com/flavor-wheel-en/"
                    target="_blank"
                    rel="noreferrer"
                >
                    "원본 참고 (Not Bad Coffee) ↗"
                </a>
            </div>

            <div class="card stack">
                <div class="row-between">
                    <strong>"선택한 향미 노트"</strong>
                    <div class="row">
                        <button
                            type="button"
                            class="btn btn-sm"
                            disabled=move || selected_notes.get().is_empty()
                            on:click=move |_| {
                                let joined = selected_notes.get_untracked().join(", ");
                                on_notify.run((format!("선택된 향미: {joined}"), false));
                            }
                        >
                            "선택 확인"
                        </button>
                        <button
                            type="button"
                            class="btn btn-sm"
                            disabled=move || selected_notes.get().is_empty()
                            on:click=move |_| selected_notes.set(Vec::new())
                        >
                            "선택 초기화"
                        </button>
                    </div>
                </div>
                <div class="metric-strip">
                    {move || {
                        let list = selected_notes.get();
                        if list.is_empty() {
                            view! { <span class="hint">"휠 조각이나 검색 결과를 클릭해 향미 노트를 모아 보세요."</span> }.into_any()
                        } else {
                            list.into_iter()
                                .map(|item| {
                                    let item_rm = item.clone();
                                    view! {
                                        <button
                                            type="button"
                                            class="chip-btn active"
                                            on:click=move |_| toggle_note.run(item_rm.clone())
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
            </div>

            <FlavorWheelExplorer
                selected_notes=selected_notes
                on_toggle_note=toggle_note
            />
        </section>
    }
}

/// Interactive sunburst SVG flavor wheel + Korean/English live search.
#[component]
pub fn FlavorWheelExplorer(
    selected_notes: RwSignal<Vec<String>>,
    on_toggle_note: Callback<String>,
) -> impl IntoView {
    let focus_cat = RwSignal::new(Option::<usize>::None);
    let focus_sub = RwSignal::new(Option::<usize>::None);
    let hover_path = RwSignal::new(String::from(
        "카테고리를 클릭해 확대하거나 향미를 선택하세요.",
    ));
    let search_q = RwSignal::new(String::new());

    let search_results = Memo::new(move |_| {
        let q = search_q.get().trim().to_lowercase();
        if q.is_empty() {
            return Vec::new();
        }
        let mut matches = Vec::new();
        for cat in FLAVOR_WHEEL {
            for sub in cat.subcategories {
                for (en, ko) in sub.notes {
                    if en.to_lowercase().contains(&q)
                        || ko.contains(&q)
                        || cat.name_en.to_lowercase().contains(&q)
                        || cat.name_ko.contains(&q)
                        || sub.name_en.to_lowercase().contains(&q)
                        || sub.name_ko.contains(&q)
                    {
                        matches.push((*en, *ko, cat.name_ko, sub.color));
                    }
                }
            }
        }
        matches
    });

    view! {
        <div class="card stack">
            <search>
                <div class="field">
                    <label for="flavor-search">"향미 검색 (한국어 / English)"</label>
                    <input
                        id="flavor-search"
                        type="search"
                        placeholder="예: 자스민, 복숭아, jasmine, citrus, chocolate..."
                        prop:value=move || search_q.get()
                        on:input=move |ev| search_q.set(event_target_value(&ev))
                    />
                </div>
            </search>

            <Show when=move || !search_q.get().trim().is_empty()>
                <div class="metric-strip">
                    {move || {
                        let results = search_results.get();
                        if results.is_empty() {
                            view! { <span class="hint">"일치하는 향미 노트가 없습니다."</span> }.into_any()
                        } else {
                            results
                                .into_iter()
                                .map(|(en, ko, cat_ko, color)| {
                                    let label = format!("{ko} ({en})");
                                    let label_click = label.clone();
                                    let is_selected = move || selected_notes.get().contains(&label);
                                    view! {
                                        <button
                                            type="button"
                                            class=move || if is_selected() { "chip-btn active" } else { "chip-btn" }
                                            style=format!("border-color: {color};")
                                            on:click=move |_| on_toggle_note.run(label_click.clone())
                                        >
                                            {format!("{cat_ko} · {ko} ({en})")}
                                        </button>
                                    }
                                })
                                .collect_view()
                                .into_any()
                        }
                    }}
                </div>
            </Show>

            <div class="wheel-layout">
                <div class="wheel-canvas">
                    <div class="wheel-breadcrumb" aria-live="polite">
                        {move || hover_path.get()}
                    </div>
                    {move || {
                        let c_idx = focus_cat.get();
                        let s_idx = focus_sub.get();
                        render_sunburst_svg(c_idx, s_idx, focus_cat, focus_sub, hover_path, on_toggle_note)
                    }}
                </div>

                <div class="stack" style="min-width: 0;">
                    <div class="row-between">
                        <strong>
                            {move || match (focus_cat.get(), focus_sub.get()) {
                                (None, _) => "1단계 · 주요 카테고리 (9개)".to_string(),
                                (Some(ci), None) => format!("{} ({}) · 세부 분류", FLAVOR_WHEEL[ci].name_ko, FLAVOR_WHEEL[ci].name_en),
                                (Some(ci), Some(si)) => {
                                    let sub = &FLAVOR_WHEEL[ci].subcategories[si];
                                    format!("{} ({}) · 세부 향미", sub.name_ko, sub.name_en)
                                }
                            }}
                        </strong>
                        <Show when=move || focus_cat.get().is_some()>
                            <button
                                type="button"
                                class="btn btn-sm"
                                on:click=move |_| {
                                    if focus_sub.get_untracked().is_some() {
                                        focus_sub.set(None);
                                    } else {
                                        focus_cat.set(None);
                                    }
                                }
                            >
                                "← 상위"
                            </button>
                        </Show>
                    </div>

                    <div class="flavor-list">
                        {move || match (focus_cat.get(), focus_sub.get()) {
                            (None, _) => FLAVOR_WHEEL
                                .iter()
                                .enumerate()
                                .map(|(ci, cat)| {
                                    view! {
                                        <button
                                            type="button"
                                            class="flavor-cat-btn"
                                            style=format!("border-inline-start: 6px solid {};", cat.color)
                                            on:click=move |_| {
                                                focus_cat.set(Some(ci));
                                                focus_sub.set(None);
                                                hover_path.set(format!("{} ({})", cat.name_ko, cat.name_en));
                                            }
                                        >
                                            <span>{format!("{} ({})", cat.name_ko, cat.name_en)}</span>
                                            <span class="hint">{format!("{}개 분류", cat.subcategories.len())}</span>
                                        </button>
                                    }
                                })
                                .collect_view()
                                .into_any(),
                            (Some(ci), None) => {
                                let cat = &FLAVOR_WHEEL[ci];
                                cat.subcategories
                                    .iter()
                                    .enumerate()
                                    .map(|(si, sub)| {
                                        view! {
                                            <button
                                                type="button"
                                                class="flavor-cat-btn"
                                                style=format!("border-inline-start: 6px solid {};", sub.color)
                                                on:click=move |_| {
                                                    focus_sub.set(Some(si));
                                                    hover_path.set(format!("{} > {} ({})", cat.name_ko, sub.name_ko, sub.name_en));
                                                }
                                            >
                                                <span>{format!("{} ({})", sub.name_ko, sub.name_en)}</span>
                                                <span class="hint">{format!("{}개 향미", sub.notes.len())}</span>
                                            </button>
                                        }
                                    })
                                    .collect_view()
                                    .into_any()
                            }
                            (Some(ci), Some(si)) => {
                                let cat = &FLAVOR_WHEEL[ci];
                                let sub = &cat.subcategories[si];
                                sub.notes
                                    .iter()
                                    .map(|(en, ko)| {
                                        let label = format!("{ko} ({en})");
                                        let label_check = label.clone();
                                        let label_click = label.clone();
                                        view! {
                                            <button
                                                type="button"
                                                class=move || {
                                                    if selected_notes.get().contains(&label_check) {
                                                        "flavor-cat-btn active"
                                                    } else {
                                                        "flavor-cat-btn"
                                                    }
                                                }
                                                style=format!("border-inline-start: 6px solid {};", sub.color)
                                                on:click=move |_| {
                                                    hover_path.set(format!("{} > {} > {ko} ({en})", cat.name_ko, sub.name_ko));
                                                    on_toggle_note.run(label_click.clone());
                                                }
                                            >
                                                <span>{format!("{ko} ({en})")}</span>
                                                <span class="hint">"선택/해제"</span>
                                            </button>
                                        }
                                    })
                                    .collect_view()
                                    .into_any()
                            }
                        }}
                    </div>
                </div>
            </div>
        </div>
    }
}

fn render_sunburst_svg(
    focus_cat: Option<usize>,
    focus_sub: Option<usize>,
    focus_cat_sig: RwSignal<Option<usize>>,
    focus_sub_sig: RwSignal<Option<usize>>,
    hover_path: RwSignal<String>,
    on_toggle_note: Callback<String>,
) -> impl IntoView {
    let cx = 240.0_f64;
    let cy = 240.0_f64;

    let mut slices = Vec::new();
    let total_notes = count_notes_in_scope(focus_cat, focus_sub).max(1) as f64;
    let mut cursor = -PI / 2.0;

    let cats_range: Vec<usize> = match focus_cat {
        Some(ci) => vec![ci],
        None => (0..FLAVOR_WHEEL.len()).collect(),
    };

    for ci in cats_range {
        let cat = &FLAVOR_WHEEL[ci];
        let subs_range: Vec<usize> = match focus_sub {
            Some(si) if focus_cat == Some(ci) => vec![si],
            _ => (0..cat.subcategories.len()).collect(),
        };

        let cat_note_count: usize = subs_range
            .iter()
            .map(|&si| cat.subcategories[si].notes.len())
            .sum();
        let cat_sweep = 2.0 * PI * (cat_note_count as f64 / total_notes);
        let cat_start = cursor;
        let cat_end = cat_start + cat_sweep;

        let mid_c = (cat_start + cat_end) / 2.0;
        let path_c = arc_wedge_path(cx, cy, 62.0, 118.0, cat_start, cat_end);
        let (lx_c, ly_c, rot_c) = label_pose(cx, cy, 90.0, mid_c);
        let cat_label = cat.name_ko;
        let cat_en = cat.name_en;
        slices.push(
            view! {
                <g
                    class="wheel-slice"
                    on:mouseenter=move |_| hover_path.set(format!("{cat_label} ({cat_en})"))
                    on:click=move |_| {
                        focus_cat_sig.set(Some(ci));
                        focus_sub_sig.set(None);
                    }
                >
                    <path d=path_c fill=cat.color stroke="var(--bg-surface)" stroke-width="1.5" />
                    {if cat_sweep > 0.22 {
                        Some(view! {
                            <text
                                class="wheel-text"
                                x=format!("{lx_c:.1}")
                                y=format!("{ly_c:.1}")
                                transform=format!("rotate({rot_c:.1} {lx_c:.1} {ly_c:.1})")
                                text-anchor="middle"
                                dominant-baseline="middle"
                            >
                                {cat_label}
                            </text>
                        })
                    } else {
                        None
                    }}
                </g>
            }
            .into_any(),
        );

        let mut sub_cursor = cat_start;
        for si in subs_range {
            let sub = &cat.subcategories[si];
            let sub_sweep = 2.0 * PI * (sub.notes.len() as f64 / total_notes);
            let sub_start = sub_cursor;
            let sub_end = sub_start + sub_sweep;

            let mid_s = (sub_start + sub_end) / 2.0;
            let path_s = arc_wedge_path(cx, cy, 119.0, 174.0, sub_start, sub_end);
            let (lx_s, ly_s, rot_s) = label_pose(cx, cy, 146.5, mid_s);
            let sub_label = sub.name_ko;
            let sub_en = sub.name_en;
            slices.push(view! {
                <g
                    class="wheel-slice"
                    on:mouseenter=move |_| hover_path.set(format!("{cat_label} > {sub_label} ({sub_en})"))
                    on:click=move |_| {
                        focus_cat_sig.set(Some(ci));
                        focus_sub_sig.set(Some(si));
                    }
                >
                    <path d=path_s fill=sub.color stroke="var(--bg-surface)" stroke-width="1.2" />
                    {if sub_sweep > 0.17 {
                        Some(view! {
                            <text
                                class="wheel-text wheel-text-sm"
                                x=format!("{lx_s:.1}")
                                y=format!("{ly_s:.1}")
                                transform=format!("rotate({rot_s:.1} {lx_s:.1} {ly_s:.1})")
                                text-anchor="middle"
                                dominant-baseline="middle"
                            >
                                {sub_label}
                            </text>
                        })
                    } else {
                        None
                    }}
                </g>
            }.into_any());

            let note_sweep = sub_sweep / sub.notes.len().max(1) as f64;
            let mut note_cursor = sub_start;
            for (en, ko) in sub.notes {
                let n_start = note_cursor;
                let n_end = n_start + note_sweep;
                let mid_n = (n_start + n_end) / 2.0;
                let path_n = arc_wedge_path(cx, cy, 175.0, 230.0, n_start, n_end);
                let (lx_n, ly_n, rot_n) = label_pose(cx, cy, 202.5, mid_n);
                let en_val = *en;
                let ko_val = *ko;
                let note_label = format!("{ko_val} ({en_val})");
                slices.push(view! {
                    <g
                        class="wheel-slice"
                        on:mouseenter=move |_| hover_path.set(format!("{cat_label} > {sub_label} > {ko_val} ({en_val})"))
                        on:click=move |_| on_toggle_note.run(note_label.clone())
                    >
                        <path d=path_n fill=sub.color fill-opacity="0.78" stroke="var(--bg-surface)" stroke-width="0.9" />
                        {if note_sweep > 0.13 {
                            Some(view! {
                                <text
                                    class="wheel-text wheel-text-xs"
                                    x=format!("{lx_n:.1}")
                                    y=format!("{ly_n:.1}")
                                    transform=format!("rotate({rot_n:.1} {lx_n:.1} {ly_n:.1})")
                                    text-anchor="middle"
                                    dominant-baseline="middle"
                                >
                                    {ko_val}
                                </text>
                            })
                        } else {
                            None
                        }}
                    </g>
                }.into_any());
                note_cursor = n_end;
            }
            sub_cursor = sub_end;
        }
        cursor = cat_end;
    }

    let center_text = match (focus_cat, focus_sub) {
        (None, _) => "전체",
        (Some(_), None) => "← 전체",
        (Some(_), Some(_)) => "← 분류",
    };

    view! {
        <svg class="wheel-svg" viewBox="0 0 480 480" role="img" aria-label="SCA 커피 플레이버 휠">
            {slices}
            <g
                class="wheel-center"
                on:click=move |_| {
                    if focus_sub_sig.get_untracked().is_some() {
                        focus_sub_sig.set(None);
                    } else {
                        focus_cat_sig.set(None);
                    }
                }
            >
                <circle cx=cx cy=cy r="58" fill="var(--bg-surface)" stroke="var(--border-strong)" stroke-width="2" />
                <text
                    x=cx
                    y=cy
                    text-anchor="middle"
                    dominant-baseline="middle"
                    class="wheel-center-text"
                >
                    {center_text}
                </text>
            </g>
        </svg>
    }
}

fn count_notes_in_scope(focus_cat: Option<usize>, focus_sub: Option<usize>) -> usize {
    match (focus_cat, focus_sub) {
        (Some(ci), Some(si)) => FLAVOR_WHEEL[ci].subcategories[si].notes.len(),
        (Some(ci), None) => FLAVOR_WHEEL[ci]
            .subcategories
            .iter()
            .map(|s| s.notes.len())
            .sum(),
        _ => FLAVOR_WHEEL
            .iter()
            .flat_map(|c| c.subcategories.iter())
            .map(|s| s.notes.len())
            .sum(),
    }
}

fn arc_wedge_path(cx: f64, cy: f64, r_inner: f64, r_outer: f64, start: f64, end: f64) -> String {
    let sweep = end - start;
    // Clamp near-full circle so SVG arc renders properly.
    let end_adj = if sweep >= 2.0 * PI - 1e-4 {
        start + 2.0 * PI - 0.002
    } else {
        end
    };
    let large = if end_adj - start > PI { 1 } else { 0 };
    let x1 = cx + r_outer * start.cos();
    let y1 = cy + r_outer * start.sin();
    let x2 = cx + r_outer * end_adj.cos();
    let y2 = cy + r_outer * end_adj.sin();
    let x3 = cx + r_inner * end_adj.cos();
    let y3 = cy + r_inner * end_adj.sin();
    let x4 = cx + r_inner * start.cos();
    let y4 = cy + r_inner * start.sin();

    format!(
        "M {x1:.2} {y1:.2} A {r_outer:.2} {r_outer:.2} 0 {large} 1 {x2:.2} {y2:.2} \
         L {x3:.2} {y3:.2} A {r_inner:.2} {r_inner:.2} 0 {large} 0 {x4:.2} {y4:.2} Z"
    )
}

fn label_pose(cx: f64, cy: f64, r: f64, mid_angle: f64) -> (f64, f64, f64) {
    let x = cx + r * mid_angle.cos();
    let y = cy + r * mid_angle.sin();
    let mut deg = mid_angle.to_degrees();
    if deg > 90.0 || deg < -90.0 {
        deg += 180.0;
    }
    (x, y, deg)
}
