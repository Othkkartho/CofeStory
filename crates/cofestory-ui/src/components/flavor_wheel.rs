use std::f64::consts::PI;

use leptos::prelude::*;

use crate::api::open_external_url;
use crate::components::sensory_lexicon::{LEXICON_SOURCE_URL, lookup_lexicon};

#[derive(Debug, Clone, PartialEq, Eq)]
struct SelectedFlavor {
    en: &'static str,
    ko: &'static str,
    cat_ko: &'static str,
    sub_ko: &'static str,
    color: &'static str,
}

/// Official 2016 SCA & World Coffee Research Coffee Taster's Flavor Wheel (v2)
/// matching `SCA_TasterWheel_English_8.5x11.pdf` exactly:
/// clockwise from 12 o'clock: Floral -> Fruity -> Sour/Fermented -> Green/Vegetative
/// -> Other -> Roasted -> Spices -> Nutty/Cocoa -> Sweet.
/// Tier-2 direct leaves (`is_leaf = true`) render in Ring 2 with an outer radial label
/// rather than duplicating into a synthetic Ring 3 wedge.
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
    /// When true, this Tier-2 wedge is a terminal descriptor on the official PDF wheel.
    is_leaf: bool,
    notes: &'static [(&'static str, &'static str, &'static str)],
}

const FLAVOR_WHEEL: &[FlavorCategory] = &[
    FlavorCategory {
        name_en: "FLORAL",
        name_ko: "꽃",
        color: "#da0d68",
        subcategories: &[
            FlavorSubcategory {
                name_en: "BLACK TEA",
                name_ko: "홍차",
                color: "#975e6d",
                is_leaf: true,
                notes: &[("Black Tea", "홍차", "#975e6d")],
            },
            FlavorSubcategory {
                name_en: "FLORAL",
                name_ko: "플로럴",
                color: "#e0719c",
                is_leaf: false,
                notes: &[
                    ("CHAMOMILE", "캐모마일", "#f99e1c"),
                    ("ROSE", "장미", "#ef5a78"),
                    ("JASMINE", "자스민", "#f7f1bd"),
                ],
            },
        ],
    },
    FlavorCategory {
        name_en: "FRUITY",
        name_ko: "과일",
        color: "#da1d23",
        subcategories: &[
            FlavorSubcategory {
                name_en: "BERRY",
                name_ko: "베리류",
                color: "#dd4c51",
                is_leaf: false,
                notes: &[
                    ("BLACKBERRY", "블랙베리", "#3e0317"),
                    ("RASPBERRY", "라즈베리", "#e62969"),
                    ("BLUEBERRY", "블루베리", "#6569b0"),
                    ("STRAWBERRY", "딸기", "#ef2d36"),
                ],
            },
            FlavorSubcategory {
                name_en: "DRIED FRUIT",
                name_ko: "말린 과일",
                color: "#c94a44",
                is_leaf: false,
                notes: &[
                    ("RAISIN", "건포도", "#b53b54"),
                    ("PRUNE", "프룬", "#a5446f"),
                ],
            },
            FlavorSubcategory {
                name_en: "OTHER FRUIT",
                name_ko: "기타 과일",
                color: "#f2684b",
                is_leaf: false,
                notes: &[
                    ("COCONUT", "코코넛", "#d07c36"),
                    ("CHERRY", "체리", "#e73451"),
                    ("POMEGRANATE", "석류", "#e65656"),
                    ("PINEAPPLE", "파인애플", "#f89a1c"),
                    ("GRAPE", "포도", "#aeb92c"),
                    ("APPLE", "사과", "#4eb849"),
                    ("PEACH", "복숭아", "#f68a5c"),
                    ("PEAR", "배", "#baa635"),
                ],
            },
            FlavorSubcategory {
                name_en: "CITRUS FRUIT",
                name_ko: "시트러스",
                color: "#f7a128",
                is_leaf: false,
                notes: &[
                    ("GRAPEFRUIT", "자몽", "#f26355"),
                    ("ORANGE", "오렌지", "#e2631e"),
                    ("LEMON", "레몬", "#fde404"),
                    ("LIME", "라임", "#7eb138"),
                ],
            },
        ],
    },
    FlavorCategory {
        name_en: "SOUR / FERMENTED",
        name_ko: "신맛/발효",
        color: "#ebb40f",
        subcategories: &[
            FlavorSubcategory {
                name_en: "SOUR",
                name_ko: "신맛 계열",
                color: "#e1c315",
                is_leaf: false,
                notes: &[
                    ("SOUR AROMATICS", "신 향미", "#9ea718"),
                    ("ACETIC ACID", "아세트산", "#94a770"),
                    ("BUTYRIC ACID", "부티르산", "#d0b24f"),
                    ("ISOVALERIC ACID", "이소발레르산", "#8eb646"),
                    ("CITRIC ACID", "구연산", "#faef07"),
                    ("MALIC ACID", "사과산", "#c1ba07"),
                ],
            },
            FlavorSubcategory {
                name_en: "ALCOHOL / FERMENTED",
                name_ko: "알코올/발효",
                color: "#b09733",
                is_leaf: false,
                notes: &[
                    ("WINEY", "와이니", "#8f1c53"),
                    ("WHISKEY", "위스키", "#b34039"),
                    ("FERMENTED", "발효", "#ba9232"),
                    ("OVERRIPE", "과숙", "#8b6439"),
                ],
            },
        ],
    },
    FlavorCategory {
        name_en: "GREEN / VEGETATIVE",
        name_ko: "풀/식물",
        color: "#197a2f",
        subcategories: &[
            FlavorSubcategory {
                name_en: "OLIVE OIL",
                name_ko: "올리브오일",
                color: "#a2b029",
                is_leaf: true,
                notes: &[("OLIVE OIL", "올리브오일", "#a2b029")],
            },
            FlavorSubcategory {
                name_en: "RAW",
                name_ko: "풋내",
                color: "#718933",
                is_leaf: true,
                notes: &[("RAW", "풋내", "#718933")],
            },
            FlavorSubcategory {
                name_en: "GREEN / VEGETATIVE",
                name_ko: "채소/허브",
                color: "#3aa255",
                is_leaf: false,
                notes: &[
                    ("UNDER-RIPE", "덜 익은", "#a2bb2b"),
                    ("PEAPOD", "완두콩 껍질", "#62aa3c"),
                    ("FRESH", "신선한 풀", "#03a653"),
                    ("DARK GREEN", "짙은 녹색", "#038549"),
                    ("VEGETATIVE", "채소 같은", "#28b44b"),
                    ("HAY-LIKE", "건초", "#a3a830"),
                    ("HERB-LIKE", "허브", "#7ac141"),
                ],
            },
            FlavorSubcategory {
                name_en: "BEANY",
                name_ko: "생두/콩",
                color: "#5e9a80",
                is_leaf: true,
                notes: &[("BEANY", "생두/콩", "#5e9a80")],
            },
        ],
    },
    FlavorCategory {
        name_en: "OTHER",
        name_ko: "기타",
        color: "#0aa3b5",
        subcategories: &[
            FlavorSubcategory {
                name_en: "PAPERY / MUSTY",
                name_ko: "종이/곰팡이",
                color: "#9db2b7",
                is_leaf: false,
                notes: &[
                    ("STALE", "묵은", "#8b8c90"),
                    ("CARDBOARD", "골판지", "#beb276"),
                    ("PAPERY", "종이", "#fefef4"),
                    ("WOODY", "우디", "#744e03"),
                    ("MOLDY / DAMP", "습한 곰팡이", "#a3a36f"),
                    ("MUSTY / DUSTY", "먼지", "#c9b583"),
                    ("MUSTY / EARTHY", "흙내음", "#978847"),
                    ("ANIMALIC", "동물성", "#9d977f"),
                    ("MEATY BROTHY", "고기 육수", "#cc7b6a"),
                    ("PHENOLIC", "페놀", "#db646a"),
                ],
            },
            FlavorSubcategory {
                name_en: "CHEMICAL",
                name_ko: "화학",
                color: "#76c0cb",
                is_leaf: false,
                notes: &[
                    ("BITTER", "쓴", "#80a89d"),
                    ("SALTY", "짠", "#def2fd"),
                    ("MEDICINAL", "약품", "#7a9bae"),
                    ("PETROLEUM", "석유", "#039fb8"),
                    ("SKUNKY", "스컹크", "#5e777b"),
                    ("RUBBER", "고무", "#120c0c"),
                ],
            },
        ],
    },
    FlavorCategory {
        name_en: "ROASTED",
        name_ko: "로스팅",
        color: "#c94930",
        subcategories: &[
            FlavorSubcategory {
                name_en: "PIPE TOBACCO",
                name_ko: "파이프 담배",
                color: "#caa465",
                is_leaf: true,
                notes: &[("PIPE TOBACCO", "파이프 담배", "#caa465")],
            },
            FlavorSubcategory {
                name_en: "TOBACCO",
                name_ko: "담배",
                color: "#dfbd7e",
                is_leaf: true,
                notes: &[("TOBACCO", "담배", "#dfbd7e")],
            },
            FlavorSubcategory {
                name_en: "BURNT",
                name_ko: "탄 내",
                color: "#be8663",
                is_leaf: false,
                notes: &[
                    ("ACRID", "매캐한", "#b9a449"),
                    ("ASHY", "재", "#899893"),
                    ("SMOKY", "스모키", "#a1743b"),
                    ("BROWN, ROAST", "강배전 향", "#894810"),
                ],
            },
            FlavorSubcategory {
                name_en: "CEREAL",
                name_ko: "곡물",
                color: "#ddaf61",
                is_leaf: false,
                notes: &[("GRAIN", "곡물", "#d0a77c"), ("MALT", "몰트", "#d09b38")],
            },
        ],
    },
    FlavorCategory {
        name_en: "SPICES",
        name_ko: "향신료",
        color: "#ad213e",
        subcategories: &[
            FlavorSubcategory {
                name_en: "PUNGENT",
                name_ko: "톡 쏘는",
                color: "#794752",
                is_leaf: true,
                notes: &[("PUNGENT", "톡 쏘는", "#794752")],
            },
            FlavorSubcategory {
                name_en: "PEPPER",
                name_ko: "후추",
                color: "#cc3d41",
                is_leaf: true,
                notes: &[("PEPPER", "후추", "#cc3d41")],
            },
            FlavorSubcategory {
                name_en: "BROWN SPICE",
                name_ko: "브라운 스파이스",
                color: "#b14d57",
                is_leaf: false,
                notes: &[
                    ("ANISE", "아니스", "#c78936"),
                    ("NUTMEG", "육두구", "#8c292c"),
                    ("CINNAMON", "시나몬", "#e5762e"),
                    ("CLOVE", "정향", "#a16c5a"),
                ],
            },
        ],
    },
    FlavorCategory {
        name_en: "NUTTY / COCOA",
        name_ko: "견과/코코아",
        color: "#a87b64",
        subcategories: &[
            FlavorSubcategory {
                name_en: "NUTTY",
                name_ko: "견과류",
                color: "#c78869",
                is_leaf: false,
                notes: &[
                    ("PEANUTS", "땅콩", "#d4ad12"),
                    ("HAZELNUT", "헤이즐넛", "#9d5433"),
                    ("ALMOND", "아몬드", "#c89f83"),
                ],
            },
            FlavorSubcategory {
                name_en: "COCOA",
                name_ko: "코코아",
                color: "#bb764c",
                is_leaf: false,
                notes: &[
                    ("CHOCOLATE", "초콜릿", "#692a19"),
                    ("DARK CHOCOLATE", "다크 초콜릿", "#470604"),
                ],
            },
        ],
    },
    FlavorCategory {
        name_en: "SWEET",
        name_ko: "단맛",
        color: "#e65832",
        subcategories: &[
            FlavorSubcategory {
                name_en: "BROWN SUGAR",
                name_ko: "흑설탕",
                color: "#d45a59",
                is_leaf: false,
                notes: &[
                    ("MOLASSES", "당밀", "#310d0f"),
                    ("MAPLE SYRUP", "메이플 시럽", "#ae341f"),
                    ("CARAMELIZED", "캐러멜", "#d78823"),
                    ("HONEY", "꿀", "#da5c1f"),
                ],
            },
            FlavorSubcategory {
                name_en: "VANILLA",
                name_ko: "바닐라",
                color: "#f89a80",
                is_leaf: true,
                notes: &[("VANILLA", "바닐라", "#f89a80")],
            },
            FlavorSubcategory {
                name_en: "VANILLIN",
                name_ko: "바닐린",
                color: "#f37674",
                is_leaf: true,
                notes: &[("VANILLIN", "바닐린", "#f37674")],
            },
            FlavorSubcategory {
                name_en: "OVERALL SWEET",
                name_ko: "전반적 단맛",
                color: "#e75b68",
                is_leaf: true,
                notes: &[("OVERALL SWEET", "전반적 단맛", "#e75b68")],
            },
            FlavorSubcategory {
                name_en: "SWEET AROMATICS",
                name_ko: "달콤한 향",
                color: "#d0545f",
                is_leaf: true,
                notes: &[("SWEET AROMATICS", "달콤한 향", "#d0545f")],
            },
        ],
    },
];

/// Standalone tab showing the official SCA/WCR Coffee Taster's Flavor Wheel
/// paired with World Coffee Research Sensory Lexicon v2.0 definitions & reference tables.
#[component]
pub fn FlavorWheelView(on_notify: Callback<(String, bool)>) -> impl IntoView {
    let selected_flavor = RwSignal::new(Option::<SelectedFlavor>::None);

    let on_select = Callback::new(move |flavor: SelectedFlavor| {
        selected_flavor.set(Some(flavor));
    });

    let open_lexicon_source = move |_| {
        leptos::task::spawn_local(async move {
            if let Err(err) = open_external_url(LEXICON_SOURCE_URL).await {
                on_notify.run((err, true));
            }
        });
    };

    view! {
        <section class="stack">
            <div class="page-header">
                <div>
                    <h1>"플레이버 휠 (Flavor Wheel)"</h1>
                    <p>"SCA / World Coffee Research 공식 플레이버 휠을 탐색하고, 향미를 선택해 Sensory Lexicon 정의와 기준표를 확인하세요."</p>
                </div>
                <button
                    type="button"
                    class="btn btn-sm"
                    on:click=open_lexicon_source
                >
                    "World Coffee Research | Sensory Lexicon ↗"
                </button>
            </div>

            <div class="card stack lexicon-card" aria-live="polite">
                {move || match selected_flavor.get() {
                    None => view! {
                        <div class="row-between" style="flex-wrap: wrap; gap: 0.75rem;">
                            <div class="stack" style="gap: 0.25rem;">
                                <strong>"WCR Sensory Lexicon 상세 정보"</strong>
                                <span class="hint">"아래 플레이버 휠, 세부 목록 또는 검색 결과에서 향미를 클릭하면 정의와 Reference / Intensity / Preparation 기준표가 표시됩니다."</span>
                            </div>
                            <button
                                type="button"
                                class="btn btn-sm"
                                on:click=move |_| {
                                    on_select.run(SelectedFlavor {
                                        en: "ROSE",
                                        ko: "장미",
                                        cat_ko: "꽃",
                                        sub_ko: "플로럴",
                                        color: "#ef5a78",
                                    });
                                }
                            >
                                "예시 보기: 장미 (Rose)"
                            </button>
                        </div>
                    }.into_any(),
                    Some(sf) => {
                        let entry = lookup_lexicon(sf.en);
                        let path_text = if sf.sub_ko == sf.ko {
                            format!("{} > {} ({})", sf.cat_ko, sf.ko, sf.en)
                        } else {
                            format!("{} > {} > {} ({})", sf.cat_ko, sf.sub_ko, sf.ko, sf.en)
                        };
                        view! {
                            <div class="stack" style="gap: 0.75rem;">
                                <div class="row-between" style="flex-wrap: wrap; gap: 0.5rem;">
                                    <div class="row" style="gap: 0.55rem; align-items: center;">
                                        <span
                                            class="lexicon-swatch"
                                            style=format!("background-color: {};", sf.color)
                                            aria-hidden="true"
                                        ></span>
                                        <h2 class="card-title" style="margin: 0;">
                                            {match entry {
                                                Some(e) => format!("{} ({})", e.display_ko, e.display_en),
                                                None => format!("{} ({})", sf.ko, sf.en),
                                            }}
                                        </h2>
                                    </div>
                                    <div class="row" style="gap: 0.45rem; align-items: center;">
                                        <span class="hint">{path_text}</span>
                                        <button
                                            type="button"
                                            class="btn btn-sm"
                                            on:click=move |_| selected_flavor.set(None)
                                        >
                                            "닫기"
                                        </button>
                                    </div>
                                </div>

                                {match entry {
                                    Some(e) => view! {
                                        <blockquote class="lexicon-definition">
                                            {e.definition_ko}
                                        </blockquote>

                                        {if e.references.is_empty() {
                                            view! {
                                                <p class="hint" style="margin: 0;">
                                                    "해당 항목은 WCR Sensory Lexicon v2.0에 별도 물리적 기준 시료 표가 수록되어 있지 않습니다."
                                                </p>
                                            }.into_any()
                                        } else {
                                            view! {
                                                <div
                                                    tabindex="0"
                                                    role="region"
                                                    aria-label="Sensory Lexicon 기준표"
                                                    class="table-wrapper"
                                                >
                                                    <table class="lexicon-table">
                                                        <thead>
                                                            <tr>
                                                                <th scope="col">"기준 시료"</th>
                                                                <th scope="col">"강도"</th>
                                                                <th scope="col">"준비 방법"</th>
                                                            </tr>
                                                        </thead>
                                                        <tbody>
                                                            {e.references.iter().map(|r| view! {
                                                                <tr>
                                                                    <th scope="row">{r.reference_ko}</th>
                                                                    <td>{r.intensity_ko}</td>
                                                                    <td>{r.preparation_ko}</td>
                                                                </tr>
                                                            }).collect_view()}
                                                        </tbody>
                                                    </table>
                                                </div>
                                            }.into_any()
                                        }}

                                        <details class="detail-disclosure lexicon-orig-block">
                                            <summary>"WCR 영문 원문 보기"</summary>
                                            <div class="detail-disclosure-body">
                                                <p style="margin: 0; font-size: 0.86rem; color: var(--text-muted);">
                                                    {e.definition}
                                                </p>
                                                {(!e.references.is_empty()).then(|| view! {
                                                    <div tabindex="0" role="region" aria-label="WCR English Reference Table" class="table-wrapper">
                                                        <table class="lexicon-table">
                                                            <thead>
                                                                <tr>
                                                                    <th scope="col">"Reference"</th>
                                                                    <th scope="col">"Intensity"</th>
                                                                    <th scope="col">"Preparation"</th>
                                                                </tr>
                                                            </thead>
                                                            <tbody>
                                                                {e.references.iter().map(|r| view! {
                                                                    <tr>
                                                                        <th scope="row">{r.reference}</th>
                                                                        <td>{r.intensity}</td>
                                                                        <td>{r.preparation}</td>
                                                                    </tr>
                                                                }).collect_view()}
                                                            </tbody>
                                                        </table>
                                                    </div>
                                                })}
                                            </div>
                                        </details>

                                        <p class="hint lexicon-attribution">
                                            "출처: "
                                            <button
                                                type="button"
                                                class="link-btn"
                                                on:click=move |_| {
                                                    leptos::task::spawn_local(async move {
                                                        let _ = open_external_url(LEXICON_SOURCE_URL).await;
                                                    });
                                                }
                                            >
                                                "World Coffee Research — Sensory Lexicon (v2.0)"
                                            </button>
                                        </p>
                                    }.into_any(),
                                    None => view! {
                                        <p class="hint" style="margin: 0;">
                                            "이 항목의 Sensory Lexicon 상세 정보를 찾을 수 없습니다."
                                        </p>
                                    }.into_any(),
                                }}
                            </div>
                        }.into_any()
                    }
                }}
            </div>

            <FlavorWheelExplorer
                selected_flavor=selected_flavor
                on_select=on_select
            />
        </section>
    }
}

/// Interactive sunburst SVG flavor wheel + Korean/English search.
#[component]
fn FlavorWheelExplorer(
    selected_flavor: RwSignal<Option<SelectedFlavor>>,
    on_select: Callback<SelectedFlavor>,
) -> impl IntoView {
    let focus_cat = RwSignal::new(Option::<usize>::None);
    let focus_sub = RwSignal::new(Option::<usize>::None);
    let hover_path = RwSignal::new(String::from(
        "카테고리를 클릭해 확대하거나 향미를 클릭해 Sensory Lexicon을 확인하세요.",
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
                for (en, ko, color) in sub.notes {
                    if en.to_lowercase().contains(&q)
                        || ko.contains(&q)
                        || cat.name_en.to_lowercase().contains(&q)
                        || cat.name_ko.contains(&q)
                        || sub.name_en.to_lowercase().contains(&q)
                        || sub.name_ko.contains(&q)
                    {
                        matches.push(SelectedFlavor {
                            en,
                            ko,
                            cat_ko: cat.name_ko,
                            sub_ko: sub.name_ko,
                            color,
                        });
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
                        autocomplete="off"
                        placeholder="예: 장미, 자스민, 복숭아, rose, jasmine, bergamot, molasses..."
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
                                .map(|sf| {
                                    let sf_click = sf.clone();
                                    let label = format!("{} · {} ({})", sf.cat_ko, sf.ko, sf.en);
                                    let en_key = sf.en;
                                    let border_style = format!("border-color: {};", sf.color);
                                    view! {
                                        <button
                                            type="button"
                                            class=move || {
                                                if selected_flavor.get().as_ref().is_some_and(|cur| cur.en == en_key) {
                                                    "chip-btn active"
                                                } else {
                                                    "chip-btn"
                                                }
                                            }
                                            style=border_style
                                            on:click=move |_| on_select.run(sf_click.clone())
                                        >
                                            {label}
                                        </button>
                                    }
                                })
                                .collect_view()
                                .into_any()
                        }
                    }}
                </div>
            </Show>

            <div class="wheel-layout wheel-layout-sca">
                <div class="wheel-canvas">
                    <div class="wheel-breadcrumb" aria-live="polite">
                        {move || hover_path.get()}
                    </div>
                    {move || {
                        let c_idx = focus_cat.get();
                        let s_idx = focus_sub.get();
                        render_sunburst_svg(c_idx, s_idx, focus_cat, focus_sub, hover_path, on_select)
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
                                    let total_items: usize = cat.subcategories.iter().map(|s| s.notes.len()).sum();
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
                                            <span class="hint">{format!("{total_items}개 향미")}</span>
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
                                        if sub.is_leaf {
                                            let (en, ko, color) = sub.notes[0];
                                            let sf = SelectedFlavor {
                                                en,
                                                ko,
                                                cat_ko: cat.name_ko,
                                                sub_ko: sub.name_ko,
                                                color,
                                            };
                                            view! {
                                                <button
                                                    type="button"
                                                    class=move || {
                                                        if selected_flavor.get().as_ref().is_some_and(|cur| cur.en == en) {
                                                            "flavor-cat-btn active"
                                                        } else {
                                                            "flavor-cat-btn"
                                                        }
                                                    }
                                                    style=format!("border-inline-start: 6px solid {color};")
                                                    on:click=move |_| {
                                                        hover_path.set(format!("{} > {ko} ({en})", cat.name_ko));
                                                        on_select.run(sf.clone());
                                                    }
                                                >
                                                    <span>{format!("{ko} ({en})")}</span>
                                                    <span class="hint">"사전 보기"</span>
                                                </button>
                                            }.into_any()
                                        } else {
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
                                            }.into_any()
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
                                    .map(|(en, ko, color)| {
                                        let sf = SelectedFlavor {
                                            en,
                                            ko,
                                            cat_ko: cat.name_ko,
                                            sub_ko: sub.name_ko,
                                            color,
                                        };
                                        let en_val = *en;
                                        let ko_val = *ko;
                                        let color_val = *color;
                                        view! {
                                            <button
                                                type="button"
                                                class=move || {
                                                    if selected_flavor.get().as_ref().is_some_and(|cur| cur.en == en_val) {
                                                        "flavor-cat-btn active"
                                                    } else {
                                                        "flavor-cat-btn"
                                                    }
                                                }
                                                style=format!("border-inline-start: 6px solid {color_val};")
                                                on:click=move |_| {
                                                    hover_path.set(format!("{} > {} > {ko_val} ({en_val})", cat.name_ko, sub.name_ko));
                                                    on_select.run(sf.clone());
                                                }
                                            >
                                                <span>{format!("{ko_val} ({en_val})")}</span>
                                                <span class="hint">"사전 보기"</span>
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
    on_select: Callback<SelectedFlavor>,
) -> impl IntoView {
    let cx = 370.0_f64;
    let cy = 370.0_f64;
    let is_overview = focus_cat.is_none();

    let mut slices = Vec::new();
    let total_notes = count_notes_in_scope(focus_cat, focus_sub).max(1) as f64;
    let mut cursor = -PI / 2.0 - 0.08;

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
        let path_c = arc_wedge_path(cx, cy, 58.0, 120.0, cat_start, cat_end);
        let (lx_c, ly_c, rot_c) = label_pose(cx, cy, 89.0, mid_c);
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
                    <path d=path_c fill=cat.color stroke="var(--bg-surface)" stroke-width="1.6" />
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
            let outer_r = if sub.is_leaf { 196.0 } else { 184.0 };
            let path_s = arc_wedge_path(cx, cy, 121.0, outer_r, sub_start, sub_end);
            let (lx_s, ly_s, rot_s) = label_pose(cx, cy, (121.0 + outer_r) / 2.0, mid_s);
            let sub_label = sub.name_ko;
            let sub_en = sub.name_en;

            if sub.is_leaf {
                let (en_val, ko_val, leaf_color) = sub.notes[0];
                let sf = SelectedFlavor {
                    en: en_val,
                    ko: ko_val,
                    cat_ko: cat_label,
                    sub_ko: sub_label,
                    color: leaf_color,
                };
                let text_fill = readable_text_color(leaf_color);
                slices.push(
                    view! {
                        <g
                            class="wheel-slice"
                            on:mouseenter=move |_| hover_path.set(format!("{cat_label} > {ko_val} ({en_val})"))
                            on:click=move |_| on_select.run(sf.clone())
                        >
                            <path d=path_s fill=leaf_color stroke="var(--bg-surface)" stroke-width="1.2" />
                            <text
                                class="wheel-text wheel-text-sm"
                                fill=text_fill
                                x=format!("{lx_s:.1}")
                                y=format!("{ly_s:.1}")
                                transform=format!("rotate({rot_s:.1} {lx_s:.1} {ly_s:.1})")
                                text-anchor="middle"
                                dominant-baseline="middle"
                            >
                                {ko_val}
                            </text>
                        </g>
                    }
                    .into_any(),
                );
            } else {
                slices.push(
                    view! {
                        <g
                            class="wheel-slice"
                            on:mouseenter=move |_| hover_path.set(format!("{cat_label} > {sub_label} ({sub_en})"))
                            on:click=move |_| {
                                focus_cat_sig.set(Some(ci));
                                focus_sub_sig.set(Some(si));
                            }
                        >
                            <path d=path_s fill=sub.color stroke="var(--bg-surface)" stroke-width="1.2" />
                            {if sub_sweep > 0.14 {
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
                    }
                    .into_any(),
                );

                let note_sweep = sub_sweep / sub.notes.len().max(1) as f64;
                let mut note_cursor = sub_start;
                for (en, ko, color) in sub.notes {
                    let n_start = note_cursor;
                    let n_end = n_start + note_sweep;
                    let mid_n = (n_start + n_end) / 2.0;
                    let path_n = arc_wedge_path(cx, cy, 185.0, 232.0, n_start, n_end);
                    let en_val = *en;
                    let ko_val = *ko;
                    let color_val = *color;
                    let sf = SelectedFlavor {
                        en: en_val,
                        ko: ko_val,
                        cat_ko: cat_label,
                        sub_ko: sub_label,
                        color: color_val,
                    };

                    // Outer radial label mirroring the official SCA PDF layout
                    let (ox, oy, orot, anchor) = outer_label_pose(cx, cy, 241.0, mid_n);
                    let outer_label = if is_overview { ko_val } else { en_val };
                    let outer_txt = if is_overview {
                        ko_val.to_string()
                    } else {
                        format!("{ko_val} ({outer_label})")
                    };
                    let inner_label_ok = !is_overview && note_sweep > 0.22;
                    let (lx_n, ly_n, rot_n) = label_pose(cx, cy, 208.5, mid_n);

                    slices.push(
                        view! {
                            <g
                                class="wheel-slice"
                                on:mouseenter=move |_| hover_path.set(format!("{cat_label} > {sub_label} > {ko_val} ({en_val})"))
                                on:click=move |_| on_select.run(sf.clone())
                            >
                                <path d=path_n fill=color_val stroke="var(--bg-surface)" stroke-width="0.9" />
                                {if inner_label_ok {
                                    Some(view! {
                                        <text
                                            class="wheel-text wheel-text-xs"
                                            fill=readable_text_color(color_val)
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
                                <text
                                    class=if is_overview { "wheel-outer-label" } else { "wheel-outer-label wheel-outer-label-lg" }
                                    x=format!("{ox:.1}")
                                    y=format!("{oy:.1}")
                                    transform=format!("rotate({orot:.1} {ox:.1} {oy:.1})")
                                    text-anchor=anchor
                                    dominant-baseline="middle"
                                >
                                    {outer_txt}
                                </text>
                            </g>
                        }
                        .into_any(),
                    );
                    note_cursor = n_end;
                }
            }
            sub_cursor = sub_end;
        }
        cursor = cat_end;
    }

    let center_text = match (focus_cat, focus_sub) {
        (None, _) => "SCA v2",
        (Some(_), None) => "← 전체",
        (Some(_), Some(_)) => "← 분류",
    };

    view! {
        <svg class="wheel-svg wheel-svg-sca" viewBox="0 0 740 740" role="img" aria-label="SCA 공식 커피 플레이버 휠 v2">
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
                <circle cx=format!("{cx:.1}") cy=format!("{cy:.1}") r="56" fill="var(--bg-surface)" stroke="var(--border)" stroke-width="2" />
                <text
                    class="wheel-center-text"
                    x=format!("{cx:.1}")
                    y=format!("{cy:.1}")
                    text-anchor="middle"
                    dominant-baseline="middle"
                >
                    {center_text}
                </text>
            </g>
        </svg>
    }
}

fn count_notes_in_scope(focus_cat: Option<usize>, focus_sub: Option<usize>) -> usize {
    match (focus_cat, focus_sub) {
        (None, _) => FLAVOR_WHEEL
            .iter()
            .flat_map(|c| c.subcategories.iter())
            .map(|s| s.notes.len())
            .sum(),
        (Some(ci), None) => FLAVOR_WHEEL[ci]
            .subcategories
            .iter()
            .map(|s| s.notes.len())
            .sum(),
        (Some(ci), Some(si)) => FLAVOR_WHEEL[ci].subcategories[si].notes.len(),
    }
}

fn arc_wedge_path(cx: f64, cy: f64, r_in: f64, r_out: f64, a0: f64, a1: f64) -> String {
    let sweep = a1 - a0;
    let clamped_a1 = if sweep >= 2.0 * PI - 1e-4 {
        a0 + 2.0 * PI - 1e-4
    } else {
        a1
    };
    let large = if (clamped_a1 - a0) > PI { 1 } else { 0 };

    let x0_out = cx + r_out * a0.cos();
    let y0_out = cy + r_out * a0.sin();
    let x1_out = cx + r_out * clamped_a1.cos();
    let y1_out = cy + r_out * clamped_a1.sin();
    let x1_in = cx + r_in * clamped_a1.cos();
    let y1_in = cy + r_in * clamped_a1.sin();
    let x0_in = cx + r_in * a0.cos();
    let y0_in = cy + r_in * a0.sin();

    format!(
        "M {x0_out:.2} {y0_out:.2} A {r_out:.2} {r_out:.2} 0 {large} 1 {x1_out:.2} {y1_out:.2} \
         L {x1_in:.2} {y1_in:.2} A {r_in:.2} {r_in:.2} 0 {large} 0 {x0_in:.2} {y0_in:.2} Z"
    )
}

fn label_pose(cx: f64, cy: f64, r: f64, angle: f64) -> (f64, f64, f64) {
    let x = cx + r * angle.cos();
    let y = cy + r * angle.sin();
    let mut deg = angle.to_degrees();
    if deg > 90.0 && deg < 270.0 {
        deg -= 180.0;
    } else if deg < -90.0 {
        deg += 180.0;
    }
    (x, y, deg)
}

fn outer_label_pose(cx: f64, cy: f64, r: f64, angle: f64) -> (f64, f64, f64, &'static str) {
    let x = cx + r * angle.cos();
    let y = cy + r * angle.sin();
    let deg = angle.to_degrees();
    let norm = ((deg % 360.0) + 360.0) % 360.0;
    if norm > 90.0 && norm < 270.0 {
        (x, y, norm - 180.0, "end")
    } else {
        (x, y, norm, "start")
    }
}

fn readable_text_color(hex: &str) -> &'static str {
    let h = hex.trim_start_matches('#');
    if h.len() != 6 {
        return "#ffffff";
    }
    let r = u8::from_str_radix(&h[0..2], 16).unwrap_or(120) as f64;
    let g = u8::from_str_radix(&h[2..4], 16).unwrap_or(120) as f64;
    let b = u8::from_str_radix(&h[4..6], 16).unwrap_or(120) as f64;
    let lum = 0.2126 * r + 0.7152 * g + 0.0722 * b;
    if lum > 170.0 { "#221915" } else { "#ffffff" }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_wheel_note_maps_to_wcr_sensory_lexicon() {
        let mut total = 0usize;
        for cat in FLAVOR_WHEEL {
            for sub in cat.subcategories {
                for (en, _ko, _color) in sub.notes {
                    let entry = lookup_lexicon(en);
                    assert!(
                        entry.is_some(),
                        "Missing WCR Sensory Lexicon entry for flavor '{en}'"
                    );
                    assert!(
                        !entry.unwrap().definition.is_empty(),
                        "Empty definition for flavor '{en}'"
                    );
                    total += 1;
                }
            }
        }
        assert_eq!(total, 85);
    }
}
