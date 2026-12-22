//! Pure Rust domain models, brewing calculations, and LWW sync merge logic for CofeStory.

pub mod cupping_note;
pub mod error;
pub mod recipe;
pub mod sync;

pub use cupping_note::{
    BrewMetrics, CreateCuppingNoteRequest, CuppingNote, CuppingScores, NoteFilter, RoastLevel,
    UpdateCuppingNoteRequest, format_duration_mmss, format_signed_diff_g,
};
pub use error::CoreError;
pub use recipe::{CreateRecipeRequest, PourSchedulePoint, PourStep, Recipe, UpdateRecipeRequest};
pub use sync::{
    CloudBackendConfig, HealthStatus, SyncMergeReport, SyncResultDto, SyncSnapshot, merge_lww,
};

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::{DateTime, Duration, Utc};

    fn sample_time() -> DateTime<Utc> {
        DateTime::parse_from_rfc3339("2026-12-22T10:00:00Z")
            .unwrap()
            .with_timezone(&Utc)
    }

    fn sample_recipe(now: DateTime<Utc>) -> Recipe {
        Recipe::from_create_request(
            CreateRecipeRequest {
                name: "V60 4:6 16g".to_string(),
                grinder: "Comandante C40".to_string(),
                dripper: "Hario V60".to_string(),
                ref_coffee_g: 16.0,
                pours: vec![
                    PourStep {
                        step_order: 1,
                        water_g: 45.0,
                        interval_sec: 0,
                    },
                    PourStep {
                        step_order: 2,
                        water_g: 60.0,
                        interval_sec: 45,
                    },
                    PourStep {
                        step_order: 3,
                        water_g: 60.0,
                        interval_sec: 45,
                    },
                    PourStep {
                        step_order: 4,
                        water_g: 75.0,
                        interval_sec: 45,
                    },
                ],
                memo: Some("Balanced cup".to_string()),
            },
            now,
        )
        .unwrap()
    }

    #[test]
    fn recipe_calculations_and_summary_match_spec() {
        let recipe = sample_recipe(sample_time());
        assert!((recipe.ref_total_water_g() - 240.0).abs() < 1e-6);
        assert!((recipe.ref_ratio().unwrap() - 15.0).abs() < 1e-6);
        assert_eq!(recipe.ref_ratio_formatted(), "1 : 15.0");
        assert_eq!(
            recipe.pour_summary(),
            "4차 | 물: 45-60-60-75g | 간격: 45-45-45초"
        );

        let schedule = recipe.cumulative_water_schedule();
        assert_eq!(schedule.len(), 4);
        assert_eq!(schedule[0].start_sec, 0);
        assert!((schedule[0].cumulative_water_g - 45.0).abs() < 1e-6);
        assert_eq!(schedule[3].start_sec, 135);
        assert!((schedule[3].cumulative_water_g - 240.0).abs() < 1e-6);
    }

    #[test]
    fn single_pour_summary_uses_dash_for_interval() {
        let recipe = Recipe::from_create_request(
            CreateRecipeRequest {
                name: "Single Pour".to_string(),
                grinder: "EK43".to_string(),
                dripper: "Origami".to_string(),
                ref_coffee_g: 15.0,
                pours: vec![PourStep {
                    step_order: 1,
                    water_g: 225.5,
                    interval_sec: 0,
                }],
                memo: None,
            },
            sample_time(),
        )
        .unwrap();
        assert_eq!(recipe.pour_summary(), "1차 | 물: 225.5g | 간격: -");
    }

    #[test]
    fn recipe_validation_rejects_bad_inputs() {
        let now = sample_time();
        let bad_order = Recipe::from_create_request(
            CreateRecipeRequest {
                name: "Bad".to_string(),
                grinder: "G".to_string(),
                dripper: "D".to_string(),
                ref_coffee_g: 15.0,
                pours: vec![PourStep {
                    step_order: 2,
                    water_g: 50.0,
                    interval_sec: 0,
                }],
                memo: None,
            },
            now,
        );
        assert!(matches!(bad_order, Err(CoreError::InvalidPourOrder { .. })));

        let bad_first_interval = Recipe::from_create_request(
            CreateRecipeRequest {
                name: "Bad".to_string(),
                grinder: "G".to_string(),
                dripper: "D".to_string(),
                ref_coffee_g: 15.0,
                pours: vec![PourStep {
                    step_order: 1,
                    water_g: 50.0,
                    interval_sec: 30,
                }],
                memo: None,
            },
            now,
        );
        assert!(matches!(
            bad_first_interval,
            Err(CoreError::InvalidFirstPourInterval { actual: 30 })
        ));
    }

    #[test]
    fn cupping_note_metrics_and_validation() {
        let now = sample_time();
        let recipe = sample_recipe(now);
        let note = CuppingNote::from_create_request(
            CreateCuppingNoteRequest {
                recipe_id: recipe.id,
                brewed_at: Some(now),
                bean_name: "Ethiopia Yirgacheffe".to_string(),
                roastery: Some("Local Roasters".to_string()),
                roast_level: RoastLevel::MediumLight,
                grinder_setting: "24 clicks".to_string(),
                water_temp_c: 92.5,
                total_time_sec: Some(165),
                actual_coffee_g: 16.5,
                actual_water_g: 245.0,
                scores: CuppingScores {
                    aroma: 4.5,
                    acidity: 4.0,
                    sweetness: 4.0,
                    bitterness: 2.5,
                    body: 3.5,
                    balance: 4.5,
                    overall: 4.5,
                },
                tasting_notes: Some("Jasmine, peach".to_string()),
                next_adjustment: Some("Grind 1 click finer".to_string()),
            },
            now,
        )
        .unwrap();

        let metrics = note.metrics(&recipe);
        assert!((metrics.coffee_diff_g - 0.5).abs() < 1e-6);
        assert!((metrics.water_diff_g - 5.0).abs() < 1e-6);
        assert!((metrics.actual_ratio.unwrap() - (245.0 / 16.5)).abs() < 1e-6);
        assert!((metrics.score_total - 27.5).abs() < 1e-6);
        assert!((metrics.score_average - (27.5 / 7.0)).abs() < 1e-6);
        assert_eq!(format_signed_diff_g(metrics.coffee_diff_g), "+0.5g");
        assert_eq!(format_signed_diff_g(-1.2), "-1.2g");
        assert_eq!(format_duration_mmss(165), "02:45");

        let bad_score = CuppingNote::from_create_request(
            CreateCuppingNoteRequest {
                recipe_id: recipe.id,
                brewed_at: None,
                bean_name: "Kenya".to_string(),
                roastery: None,
                roast_level: RoastLevel::Light,
                grinder_setting: "22".to_string(),
                water_temp_c: 93.0,
                total_time_sec: None,
                actual_coffee_g: 15.0,
                actual_water_g: 240.0,
                scores: CuppingScores {
                    aroma: 5.5,
                    ..CuppingScores::default()
                },
                tasting_notes: None,
                next_adjustment: None,
            },
            now,
        );
        assert!(matches!(bad_score, Err(CoreError::InvalidScore { .. })));
    }

    #[test]
    fn merge_lww_resolves_conflicts_and_prefers_tombstone_on_tie() {
        let t0 = sample_time();
        let t1 = t0 + Duration::seconds(30);

        let recipe_local = sample_recipe(t0);
        let mut recipe_remote = recipe_local.clone();
        recipe_remote.name = "Remote Newer Name".to_string();
        recipe_remote.updated_at = t1;

        let mut recipe_tie_local = sample_recipe(t0);
        let mut recipe_tie_remote = recipe_tie_local.clone();
        recipe_tie_remote.soft_delete(t0);

        let mut local_only = sample_recipe(t0);
        local_only.name = "Local Only".to_string();
        let local_only_id = local_only.id;

        // Equal timestamp deletion check also works when local holds the tombstone.
        recipe_tie_local.is_deleted = false;

        let local = SyncSnapshot {
            schema_version: 1,
            exported_at: t0,
            recipes: vec![recipe_local.clone(), recipe_tie_local.clone(), local_only],
            cupping_notes: Vec::new(),
        };
        let remote = SyncSnapshot {
            schema_version: 1,
            exported_at: t1,
            recipes: vec![recipe_remote.clone(), recipe_tie_remote.clone()],
            cupping_notes: Vec::new(),
        };

        let (merged, report) = merge_lww(&local, &remote);
        assert_eq!(report.recipes_total, 3);
        assert_eq!(report.recipes_updated_from_remote, 2);
        assert_eq!(report.recipes_updated_from_local, 1);

        let winner_newer = merged
            .recipes
            .iter()
            .find(|r| r.id == recipe_local.id)
            .unwrap();
        assert_eq!(winner_newer.name, "Remote Newer Name");

        let winner_tie = merged
            .recipes
            .iter()
            .find(|r| r.id == recipe_tie_local.id)
            .unwrap();
        assert!(winner_tie.is_deleted);

        assert!(merged.recipes.iter().any(|r| r.id == local_only_id));
    }

    #[test]
    fn roast_level_round_trip() {
        for level in RoastLevel::all() {
            let parsed: RoastLevel = level.as_str().parse().unwrap();
            assert_eq!(parsed, level);
        }
        assert!("ultra".parse::<RoastLevel>().is_err());
    }
}
