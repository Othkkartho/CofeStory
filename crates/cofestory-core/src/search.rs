//! Korean-aware text search, recipe filtering, and picker ordering helpers.

use crate::bean::Bean;
use crate::equipment::{DripperShape, EquipmentItem, EquipmentKind};
use crate::recipe::{Recipe, WaterRecommendation};

/// Leading consonants in Unicode Hangul syllable composition order.
const CHOSEONG: [char; 19] = [
    'ㄱ', 'ㄲ', 'ㄴ', 'ㄷ', 'ㄸ', 'ㄹ', 'ㅁ', 'ㅂ', 'ㅃ', 'ㅅ', 'ㅆ', 'ㅇ', 'ㅈ', 'ㅉ', 'ㅊ', 'ㅋ',
    'ㅌ', 'ㅍ', 'ㅎ',
];

/// Returns the leading consonant of a precomposed Hangul syllable.
fn hangul_choseong(ch: char) -> Option<char> {
    match ch {
        '\u{AC00}'..='\u{D7A3}' => {
            // Each leading consonant spans 21 vowels * 28 finals = 588 syllables.
            let idx = ((ch as u32) - 0xAC00) / 588;
            CHOSEONG.get(idx as usize).copied()
        }
        _ => None,
    }
}

fn is_choseong_jamo(ch: char) -> bool {
    CHOSEONG.contains(&ch)
}

fn char_matches(needle: char, hay: char) -> bool {
    needle == hay || (is_choseong_jamo(needle) && hangul_choseong(hay) == Some(needle))
}

/// Substring match; `needle` must be non-empty.
fn contains_token(hay: &[char], needle: &[char]) -> bool {
    hay.windows(needle.len())
        .any(|window| needle.iter().zip(window).all(|(&n, &h)| char_matches(n, h)))
}

/// Case-insensitive LIKE-style search with Hangul choseong (initial consonant) support.
///
/// Every whitespace-separated token of `query` must occur in `text`, in any order. Tokens are
/// also matched against `text` without whitespace, so `"ㅋㄹㄹㅁㅌㅋ"` matches `"클라리멘토 콘"`.
/// A blank query matches everything.
pub fn matches_like_or_choseong(text: &str, query: &str) -> bool {
    let query = query.trim().to_lowercase();
    if query.is_empty() {
        return true;
    }

    let hay_raw: Vec<char> = text.to_lowercase().chars().collect();
    let hay_compact: Vec<char> = hay_raw
        .iter()
        .copied()
        .filter(|c| !c.is_whitespace())
        .collect();

    query.split_whitespace().all(|token| {
        let needle: Vec<char> = token.chars().collect();
        contains_token(&hay_raw, &needle) || contains_token(&hay_compact, &needle)
    })
}

/// Returns true if the recipe's searchable text fields match `query`.
pub fn matches_recipe_query(recipe: &Recipe, query: &str) -> bool {
    let water = recipe
        .water_recommendation
        .as_ref()
        .map(WaterRecommendation::formatted);
    let text = [
        Some(recipe.name.as_str()),
        Some(recipe.dripper.as_str()),
        recipe.grinder.as_deref(),
        recipe.filter.as_deref(),
        recipe.description.as_deref(),
        water.as_deref(),
        recipe.memo.as_deref(),
        Some(recipe.recipe_category.label_ko()),
    ]
    .into_iter()
    .chain(
        recipe
            .additives
            .iter()
            .flat_map(|a| [Some(a.name.as_str()), a.note.as_deref()]),
    )
    .flatten()
    .collect::<Vec<_>>()
    .join(" ");

    matches_like_or_choseong(&text, query)
}

/// Guesses the dripper geometry from its name when no registered shape is available.
fn infer_dripper_shape(dripper_name: &str) -> Option<DripperShape> {
    let name = dripper_name.to_lowercase();
    let has_any = |keywords: &[&str]| keywords.iter().any(|k| name.contains(k));

    if has_any(&["하이브리드", "hybrid"]) {
        Some(DripperShape::Hybrid)
    } else if has_any(&["플랫", "flat"]) {
        Some(DripperShape::FlatBottom)
    } else if has_any(&["콘", "cone", "v60"]) {
        Some(DripperShape::Cone)
    } else {
        None
    }
}

/// Returns true if the recipe's dripper belongs to `filter_type`.
///
/// `filter_type` is `""` (no filter), `"switch"`, `"cone"`, `"flat_bottom"`, or `"hybrid"`;
/// unrecognized values match nothing. The registered equipment shape takes precedence over the
/// shape inferred from the dripper name.
pub fn recipe_matches_dripper_type(
    recipe: &Recipe,
    filter_type: &str,
    equipment: &[EquipmentItem],
) -> bool {
    let ft = filter_type.trim().to_ascii_lowercase();
    if ft.is_empty() {
        return true;
    }

    let dripper_name = recipe.dripper.trim().to_lowercase();
    let matched = equipment.iter().find(|e| {
        e.kind == EquipmentKind::Dripper
            && !e.is_deleted
            && e.name.trim().to_lowercase() == dripper_name
    });

    let target = match ft.as_str() {
        "switch" => return recipe.is_switch_dripper || matched.is_some_and(|e| e.is_switch),
        "cone" => DripperShape::Cone,
        "flat_bottom" => DripperShape::FlatBottom,
        "hybrid" => DripperShape::Hybrid,
        _ => return false,
    };

    matched
        .and_then(|e| e.dripper_shape)
        .or_else(|| infer_dripper_shape(&dripper_name))
        == Some(target)
}

/// Sorts beans for selection pickers: highest archive number first, then unnumbered beans,
/// breaking ties by newest `created_at` and finally by `id`.
pub fn sort_beans_for_picker(beans: &mut [Bean]) {
    // `None < Some(_)`, so the reversed comparison places unnumbered beans last.
    beans.sort_by(|a, b| {
        b.archive_number
            .cmp(&a.archive_number)
            .then_with(|| b.created_at.cmp(&a.created_at))
            .then_with(|| b.id.cmp(&a.id))
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::bean::CreateBeanRequest;
    use crate::recipe::{AdditiveTiming, RecipeAdditive, RecipeCategory, WaterRecommendationKind};
    use chrono::{DateTime, Duration, Utc};
    use uuid::Uuid;

    const CLARIMENTO: &str = "클라리멘토 핫 콘 - COZY, BLOOM";

    fn sample_time() -> DateTime<Utc> {
        DateTime::parse_from_rfc3339("2026-12-25T10:00:00Z")
            .unwrap()
            .with_timezone(&Utc)
    }

    fn recipe(dripper: &str) -> Recipe {
        let now = sample_time();
        Recipe {
            id: Uuid::new_v4(),
            name: "아침 레시피".to_string(),
            grinder: None,
            dripper: dripper.to_string(),
            filter: None,
            brew_style: Default::default(),
            recipe_category: Default::default(),
            additives: Vec::new(),
            ice_g: None,
            is_switch_dripper: false,
            grind: Default::default(),
            water_temp_min_c: None,
            water_temp_max_c: None,
            ref_coffee_g: 15.0,
            ref_yield_g: None,
            ref_yield_max_g: None,
            total_time_min_sec: None,
            total_time_max_sec: None,
            pours: Vec::new(),
            description: None,
            water_recommendation: None,
            memo: None,
            created_at: now,
            updated_at: now,
            is_deleted: false,
        }
    }

    fn dripper(name: &str, shape: Option<DripperShape>, is_switch: bool) -> EquipmentItem {
        let now = sample_time();
        EquipmentItem {
            id: Uuid::new_v4(),
            kind: EquipmentKind::Dripper,
            name: name.to_string(),
            is_switch,
            dripper_shape: shape,
            filter_shape: None,
            grinder_calibration: None,
            memo: None,
            created_at: now,
            updated_at: now,
            is_deleted: false,
        }
    }

    /// Asserts that, among all filter types, only those in `expected` match.
    fn assert_types(recipe: &Recipe, equipment: &[EquipmentItem], expected: &[&str]) {
        for ft in ["cone", "flat_bottom", "hybrid", "switch"] {
            assert_eq!(
                recipe_matches_dripper_type(recipe, ft, equipment),
                expected.contains(&ft),
                "dripper={} filter={ft}",
                recipe.dripper
            );
        }
    }

    #[test]
    fn choseong_extraction_covers_syllable_block_bounds() {
        assert_eq!(hangul_choseong('가'), Some('ㄱ'));
        assert_eq!(hangul_choseong('깋'), Some('ㄱ'));
        assert_eq!(hangul_choseong('까'), Some('ㄲ'));
        assert_eq!(hangul_choseong('힣'), Some('ㅎ'));
        assert_eq!(hangul_choseong('ㄱ'), None);
        assert_eq!(hangul_choseong('a'), None);
    }

    #[test]
    fn multi_token_like_requires_every_token() {
        for query in [
            "클라리멘토 콘 BLOOM",
            "클라리멘토 콘 bloom",
            "  cozy   클라리멘토 ",
            "콘",
        ] {
            assert!(matches_like_or_choseong(CLARIMENTO, query), "{query}");
        }
        for query in ["클라리멘토 없는단어", "ㅂㅂㅂ", "ㅋㄹㄹㅁㅌ ㅂㅂㅂ"] {
            assert!(!matches_like_or_choseong(CLARIMENTO, query), "{query}");
        }
    }

    #[test]
    fn blank_query_matches_everything() {
        assert!(matches_like_or_choseong(CLARIMENTO, ""));
        assert!(matches_like_or_choseong("", "  \t "));
        assert!(!matches_like_or_choseong("", "콘"));
    }

    #[test]
    fn choseong_and_mixed_queries_match() {
        for (text, query) in [
            (CLARIMENTO, "ㅋㄹㄹㅁㅌ"),
            ("클라리멘토 콘", "ㅋㄹㄹㅁㅌㅋ"),
            ("하리오 V60", "ㅎㄹㅇ v60"),
            ("클라리멘토", "클라ㄹ"),
        ] {
            assert!(matches_like_or_choseong(text, query), "{text} / {query}");
        }
        // A full syllable in the query must not match on its leading consonant alone.
        assert!(!matches_like_or_choseong("클라리멘토", "카"));
    }

    #[test]
    fn recipe_query_searches_all_text_fields() {
        let mut r = recipe("하리오 V60");
        r.grinder = Some("코만단테".to_string());
        r.filter = Some("아바카".to_string());
        r.description = Some("산뜻한 한 잔".to_string());
        r.water_recommendation = Some(WaterRecommendation {
            kind: WaterRecommendationKind::Ppm,
            value: "80".to_string(),
        });
        r.memo = Some("Slow pour".to_string());

        for query in [
            "아침",
            "ㅎㄹㅇ",
            "코만단테",
            "ㅇㅂㅋ",
            "산뜻한",
            "80 ppm",
            "slow",
            "ㅇㅊ v60 SLOW",
        ] {
            assert!(matches_recipe_query(&r, query), "{query}");
        }
        assert!(!matches_recipe_query(&r, "오리가미"));
    }

    #[test]
    fn recipe_query_searches_category_and_additives() {
        let mut r = recipe("V60");
        assert!(matches_recipe_query(&r, "브루잉"));
        assert!(!matches_recipe_query(&r, "바리에이션"));

        r.recipe_category = RecipeCategory::Variation;
        r.additives = vec![
            RecipeAdditive {
                name: "오트 우유".to_string(),
                amount: 120.0,
                unit: "ml".to_string(),
                temp_c: Some(60.0),
                timing: AdditiveTiming::AfterBrew,
                note: Some("스팀 밀크".to_string()),
            },
            RecipeAdditive {
                name: "Vanilla Syrup".to_string(),
                amount: 10.0,
                unit: "g".to_string(),
                temp_c: None,
                timing: AdditiveTiming::BeforeBrew,
                note: None,
            },
        ];
        for query in [
            "바리에이션",
            "ㅂㄹㅇㅇㅅ",
            "우유",
            "ㅇㅌㅇㅇ",
            "스팀",
            "ㅅㅌ",
            "vanilla v60",
        ] {
            assert!(matches_recipe_query(&r, query), "{query}");
        }
        assert!(!matches_recipe_query(&r, "초콜릿"));
    }

    #[test]
    fn dripper_type_uses_registered_shape() {
        let equipment = [
            dripper("Origami", Some(DripperShape::Cone), false),
            dripper("오레아", Some(DripperShape::FlatBottom), false),
            dripper("UFO", Some(DripperShape::Hybrid), false),
            dripper("Hario Switch", Some(DripperShape::Cone), true),
            // The registered shape wins over the name keyword.
            dripper("Flat V60", Some(DripperShape::Hybrid), false),
        ];
        assert_types(&recipe(" origami "), &equipment, &["cone"]);
        assert_types(&recipe("오레아"), &equipment, &["flat_bottom"]);
        assert_types(&recipe("ufo"), &equipment, &["hybrid"]);
        assert_types(&recipe("hario switch"), &equipment, &["cone", "switch"]);
        assert_types(&recipe("Flat V60"), &equipment, &["hybrid"]);
    }

    #[test]
    fn dripper_type_falls_back_to_name() {
        for (name, expected) in [
            ("하리오 V60", "cone"),
            ("클라리멘토 콘", "cone"),
            ("Some CONE", "cone"),
            ("칼리타 플랫", "flat_bottom"),
            ("플랫바텀 드리퍼", "flat_bottom"),
            ("Flat Dripper", "flat_bottom"),
            ("하이브리드 드리퍼", "hybrid"),
            ("Hybrid Cone", "hybrid"),
        ] {
            assert_types(&recipe(name), &[], &[expected]);
        }
        assert_types(&recipe("Origami"), &[], &[]);

        // Registered without a shape: still inferred from the name.
        assert_types(&recipe("V60"), &[dripper("V60", None, false)], &["cone"]);

        let mut switch_recipe = recipe("Origami");
        switch_recipe.is_switch_dripper = true;
        assert_types(&switch_recipe, &[], &["switch"]);
    }

    #[test]
    fn dripper_type_ignores_deleted_and_non_dripper_equipment() {
        let mut deleted = dripper("Origami", Some(DripperShape::Cone), true);
        deleted.is_deleted = true;
        let mut grinder = dripper("Origami", Some(DripperShape::Cone), true);
        grinder.kind = EquipmentKind::Grinder;
        assert_types(&recipe("Origami"), &[deleted, grinder], &[]);
    }

    #[test]
    fn dripper_type_blank_and_unknown_filters() {
        let r = recipe("Origami");
        assert!(recipe_matches_dripper_type(&r, "  ", &[]));
        assert!(!recipe_matches_dripper_type(&r, "unknown", &[]));
        assert!(recipe_matches_dripper_type(&recipe("V60"), " CONE ", &[]));
    }

    #[test]
    fn picker_sorts_by_archive_number_then_newest() {
        let make = |name: &str, number: Option<u64>, offset_min: i64| {
            let mut bean = Bean::from_create_request(
                CreateBeanRequest {
                    name: name.to_string(),
                    ..CreateBeanRequest::default()
                },
                sample_time() + Duration::minutes(offset_min),
            )
            .unwrap();
            bean.archive_number = number;
            bean
        };
        let mut low_id = make("tie-low-id", None, 1);
        low_id.id = Uuid::from_u128(1);
        let mut high_id = make("tie-high-id", None, 1);
        high_id.id = Uuid::from_u128(2);

        let mut beans = vec![
            make("none-old", None, 0),
            make("#2", Some(2), 9),
            low_id,
            make("#5", Some(5), 2),
            high_id,
            make("none-new", None, 8),
            make("#1", Some(1), 3),
        ];
        sort_beans_for_picker(&mut beans);
        let names: Vec<_> = beans.iter().map(|b| b.name.as_str()).collect();
        assert_eq!(
            names,
            [
                "#5",
                "#2",
                "#1",
                "none-new",
                "tie-high-id",
                "tie-low-id",
                "none-old"
            ]
        );
    }
}
