//! Pure Rust domain models, brewing calculations, and LWW sync merge logic for CofeStory.

pub mod ai;
pub mod bean;
pub mod cupping_note;
pub mod equipment;
pub mod error;
pub mod preferences;
pub mod recipe;
pub mod roastery;
pub mod search;
pub mod sync;

pub use ai::{
    AiAttachment, AiChatMessage, AiChatRequest, AiChatResponse, AiChatRole, AiConfigDto,
    AiModelOption, AiModelsRequest, AiModelsResponse, AiProvider, AiRuntimeInfoDto,
    AiThinkingLevel, AiTokenGenerateResponse, AiToolAction, DEFAULT_LMSTUDIO_BASE_URL,
    DEFAULT_LOCAL_MCP_PORT, DEFAULT_OLLAMA_BASE_URL, LocalLlmProbeRequest, LocalLlmProbeResponse,
    MAX_AI_ATTACHMENT_BYTES, MAX_AI_ATTACHMENTS_PER_MESSAGE, MAX_AI_TEXT_ATTACHMENT_CHARS,
    UpdateAiConfigRequest, build_http_mcp_snippet, build_mcp_remote_bridge_snippet,
    build_stdio_mcp_snippet, normalize_https_remote_origin, normalize_local_llm_base_url,
    validate_local_mcp_port,
};
pub use bean::{
    Bean, BeanType, BlendComponent, CreateBeanRequest, UpdateBeanRequest,
    parse_archive_number_query,
};
pub use cupping_note::{
    BrewMetrics, CoeScores, CreateCuppingNoteRequest, CuppingNote, CuppingScores, NoteFilter,
    NoteSortBy, RoastLevel, ScoreSystem, UpdateCuppingNoteRequest, calculate_extraction_yield,
    format_duration_mmss, format_extraction_yield, format_signed_diff_g,
};
pub use equipment::{
    CreateEquipmentRequest, DripperShape, EquipmentItem, EquipmentKind, FilterShape,
    GrinderCalibrationPoint, GrinderClickCalibration, GrinderClickMatch, UpdateEquipmentRequest,
    format_click,
};
pub use error::CoreError;
pub use preferences::{
    BeanFieldConfig, BeanFilterState, BeanSortBy, RecipeFieldConfig, RecipeFilterState,
    RecipeSortBy, UserPreferences, reorder_custom_ids, sort_beans, sort_recipes,
};
pub use recipe::{
    AdditiveTiming, BrewPhase, BrewPhaseSegment, BrewStyle, BrewTimerPlan, CreateRecipeRequest,
    GrindSpec, PourMethod, PourSchedulePoint, PourStep, Recipe, RecipeAdditive, RecipeCategory,
    SwitchInterval, SwitchPreAlert, SwitchState, SwitchTransitionEvent, TimerAxisLayout,
    TimerAxisTick, TimerTickKind, UpdateRecipeRequest, WaterRecommendation,
    WaterRecommendationKind,
};
pub use roastery::{CreateRoasteryRequest, Roastery, UpdateRoasteryRequest};
pub use search::{
    matches_like_or_choseong, matches_recipe_query, recipe_matches_dripper_type,
    sort_beans_for_picker,
};
pub use sync::{
    CloudBackendConfig, CloudConnectionMode, DbImportMode, DbImportRequest, DbImportResultDto,
    DbSnapshotCounts, DetectedCloudFolders, HealthStatus, QuotaOverrideRequest, SyncMergeReport,
    SyncOverviewDto, SyncQuotaState, SyncResultDto, SyncSecretStatus, SyncSettings, SyncSnapshot,
    SyncTriggerMode, UpdateSyncSettingsRequest, merge_lww,
};

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::{DateTime, Duration, Utc};

    fn sample_time() -> DateTime<Utc> {
        DateTime::parse_from_rfc3339("2026-12-25T10:00:00Z")
            .unwrap()
            .with_timezone(&Utc)
    }

    fn simple_pour(step_order: u8, water_g: f64, interval_sec: u32) -> PourStep {
        PourStep {
            step_order,
            water_g,
            interval_sec,
            agitate: false,
            agitation_note: None,
            switch_state: None,
            switch_open_after_sec: None,
            water_temp_c: None,
            flow_rate_g_per_sec: None,
            pour_method: None,
        }
    }

    fn sample_recipe(now: DateTime<Utc>) -> Recipe {
        Recipe::from_create_request(
            CreateRecipeRequest {
                name: "Switch Hybrid 16g".to_string(),
                grinder: None,
                dripper: "Hario Switch".to_string(),
                filter: None,
                brew_style: BrewStyle::Hot,
                recipe_category: RecipeCategory::Filter,
                additives: Vec::new(),
                ice_g: None,
                is_switch_dripper: true,
                grind: GrindSpec {
                    min_setting: Some("22".to_string()),
                    max_setting: Some("26".to_string()),
                    min_micron: Some(600),
                    max_micron: Some(750),
                },
                water_temp_min_c: Some(90.0),
                water_temp_max_c: Some(93.0),
                ref_coffee_g: 16.0,
                ref_yield_g: Some(210.0),
                ref_yield_max_g: None,
                total_time_min_sec: None,
                total_time_max_sec: None,
                pours: vec![
                    PourStep {
                        agitate: true,
                        agitation_note: Some("Swirl twice".to_string()),
                        switch_state: Some(SwitchState::Closed),
                        switch_open_after_sec: Some(40),
                        water_temp_c: Some(93.0),
                        ..simple_pour(1, 45.0, 45)
                    },
                    PourStep {
                        switch_state: Some(SwitchState::Open),
                        ..simple_pour(2, 60.0, 45)
                    },
                    simple_pour(3, 60.0, 45),
                    PourStep {
                        water_temp_c: Some(88.0),
                        ..simple_pour(4, 75.0, 45)
                    },
                ],
                memo: Some("Balanced hybrid cup".to_string()),
                description: None,
                water_recommendation: None,
            },
            now,
        )
        .unwrap()
    }

    #[test]
    fn recipe_optional_equipment_ranges_and_schedule() {
        let recipe = sample_recipe(sample_time());
        assert!(recipe.grinder.is_none());
        assert!(recipe.filter.is_none());
        assert!(recipe.is_switch_dripper);
        assert_eq!(recipe.grind.summary().as_deref(), Some("22~26 / 600~750µm"));
        assert_eq!(recipe.temp_range_formatted().as_deref(), Some("90~93°C"));
        assert!((recipe.ref_total_water_g() - 240.0).abs() < 1e-6);
        assert_eq!(recipe.ref_ratio_formatted(), "1 : 15.0");
        assert_eq!(
            recipe.pour_summary(),
            "4차 | 물: 45-60-60-75g | 간격: 45-45-45-45초"
        );
        assert_eq!(recipe.total_time_min_sec, Some(180));
        assert_eq!(recipe.intervals_total_sec(), Some(180));

        let schedule = recipe.cumulative_water_schedule();
        assert_eq!(schedule.len(), 4);
        assert!(schedule[0].agitate);
        assert_eq!(schedule[0].switch_state, Some(SwitchState::Closed));
        assert_eq!(schedule[0].switch_open_after_sec, Some(40));
        assert_eq!(schedule[0].water_temp_c, Some(93.0));
        assert!(!schedule[2].agitate);
        assert_eq!(schedule[3].start_sec, 135);
        assert_eq!(schedule[3].water_temp_c, Some(88.0));
    }

    #[test]
    fn single_pour_summary_uses_dash_for_interval() {
        let recipe = Recipe::from_create_request(
            CreateRecipeRequest {
                name: "Single Pour".to_string(),
                grinder: Some("EK43".to_string()),
                dripper: "Origami".to_string(),
                filter: Some("Cafec Abaca".to_string()),
                brew_style: BrewStyle::Hot,
                recipe_category: RecipeCategory::Filter,
                additives: Vec::new(),
                ice_g: None,
                is_switch_dripper: false,
                grind: GrindSpec::default(),
                water_temp_min_c: Some(92.0),
                water_temp_max_c: None,
                ref_coffee_g: 15.0,
                ref_yield_g: None,
                ref_yield_max_g: None,
                total_time_min_sec: None,
                total_time_max_sec: None,
                pours: vec![simple_pour(1, 225.5, 0)],
                description: None,
                water_recommendation: None,
                memo: None,
            },
            sample_time(),
        )
        .unwrap();
        assert_eq!(recipe.pour_summary(), "1차 | 물: 225.5g | 간격: -");
        assert_eq!(recipe.temp_range_formatted().as_deref(), Some("92°C"));
    }

    #[test]
    fn recipe_validation_rejects_bad_ranges_and_order() {
        let now = sample_time();
        let bad_micron = Recipe::from_create_request(
            CreateRecipeRequest {
                name: "Bad Micron".to_string(),
                grinder: None,
                dripper: "V60".to_string(),
                filter: None,
                brew_style: BrewStyle::Hot,
                recipe_category: RecipeCategory::Filter,
                additives: Vec::new(),
                ice_g: None,
                is_switch_dripper: false,
                grind: GrindSpec {
                    min_setting: None,
                    max_setting: None,
                    min_micron: Some(800),
                    max_micron: Some(600),
                },
                water_temp_min_c: None,
                water_temp_max_c: None,
                ref_coffee_g: 15.0,
                ref_yield_g: None,
                ref_yield_max_g: None,
                total_time_min_sec: None,
                total_time_max_sec: None,
                pours: vec![simple_pour(1, 240.0, 0)],
                description: None,
                water_recommendation: None,
                memo: None,
            },
            now,
        );
        assert!(matches!(
            bad_micron,
            Err(CoreError::InvalidRange {
                field: "grind.micron"
            })
        ));

        let bad_temp_range = Recipe::from_create_request(
            CreateRecipeRequest {
                name: "Bad Temp".to_string(),
                grinder: None,
                dripper: "V60".to_string(),
                filter: None,
                brew_style: BrewStyle::Hot,
                recipe_category: RecipeCategory::Filter,
                additives: Vec::new(),
                ice_g: None,
                is_switch_dripper: false,
                grind: GrindSpec::default(),
                water_temp_min_c: Some(95.0),
                water_temp_max_c: Some(90.0),
                ref_coffee_g: 15.0,
                ref_yield_g: None,
                ref_yield_max_g: None,
                total_time_min_sec: None,
                total_time_max_sec: None,
                pours: vec![simple_pour(1, 240.0, 0)],
                description: None,
                water_recommendation: None,
                memo: None,
            },
            now,
        );
        assert!(matches!(
            bad_temp_range,
            Err(CoreError::InvalidRange {
                field: "water_temp_c"
            })
        ));

        let bad_total_time = Recipe::from_create_request(
            CreateRecipeRequest {
                name: "Bad".to_string(),
                grinder: None,
                dripper: "V60".to_string(),
                filter: None,
                brew_style: BrewStyle::Hot,
                recipe_category: RecipeCategory::Filter,
                additives: Vec::new(),
                ice_g: None,
                is_switch_dripper: false,
                grind: GrindSpec::default(),
                water_temp_min_c: None,
                water_temp_max_c: None,
                ref_coffee_g: 15.0,
                ref_yield_g: None,
                ref_yield_max_g: None,
                total_time_min_sec: Some(60),
                total_time_max_sec: None,
                pours: vec![
                    simple_pour(1, 50.0, 45),
                    simple_pour(2, 100.0, 45),
                    simple_pour(3, 90.0, 0),
                ],
                description: None,
                water_recommendation: None,
                memo: None,
            },
            now,
        );
        assert!(matches!(
            bad_total_time,
            Err(CoreError::InvalidTotalTime {
                total_sec: 60,
                min_required_sec: 90
            })
        ));
    }

    #[test]
    fn cupping_note_100pt_three_tastes_yield_and_validation() {
        let now = sample_time();
        let recipe = sample_recipe(now);
        let note = CuppingNote::from_create_request(
            CreateCuppingNoteRequest {
                recipe_id: recipe.id,
                brewed_at: Some(now),
                consumed_date: Some("2026-12-24".to_string()),
                bean_id: None,
                bean_name: "Ethiopia Yirgacheffe".to_string(),
                roastery: Some("Local Roasters".to_string()),
                roast_date: Some("2026-12-20".to_string()),
                roast_level: RoastLevel::MediumLight,
                actual_grinder: Some("Comandante C40".to_string()),
                actual_filter: Some("Cafec T-90".to_string()),
                grinder_setting: "24 clicks".to_string(),
                actual_micron: Some(680),
                water_temp_c: 92.5,
                total_time_sec: Some(165),
                actual_coffee_g: 16.5,
                actual_water_g: 245.0,
                actual_yield_g: Some(214.5),
                tds_percent: Some(1.38),
                scores: CuppingScores {
                    aroma: 3.5,
                    acidity: 4.5,
                    sweetness: 4.0,
                    bitterness: 2.0,
                    body: 3.5,
                    overall_score: 88.5,
                    ..CuppingScores::default()
                },
                tasting_notes: Some("Jasmine, peach".to_string()),
                cupping_memo: Some("Clean sweet finish".to_string()),
            },
            now,
        )
        .unwrap();
        assert_eq!(note.effective_consumed_date(), "2026-12-24");

        let metrics = note.metrics(&recipe);
        assert!((metrics.coffee_diff_g - 0.5).abs() < 1e-6);
        assert!((metrics.water_diff_g - 5.0).abs() < 1e-6);
        assert!((metrics.yield_diff_g.unwrap() - 4.5).abs() < 1e-6);
        assert_eq!(metrics.ref_yield_g, Some(210.0));
        assert_eq!(
            recipe.ref_yield_ratio_formatted().as_deref(),
            Some("1 : 13.1")
        );
        assert!((metrics.overall_score - 88.5).abs() < 1e-6);
        assert!((metrics.taste_average - 3.5).abs() < 1e-6);
        assert_eq!(
            note.scores.as_taste_axes(),
            [
                ("아로마", 3.5),
                ("산미", 4.5),
                ("단맛", 4.0),
                ("쓴맛", 2.0),
                ("바디감", 3.5),
            ]
        );
        let bad_body = CuppingScores {
            body: 5.5,
            ..CuppingScores::default()
        };
        assert!(matches!(
            bad_body.validate(),
            Err(CoreError::InvalidScore { field: "body", .. })
        ));
        assert!((note.yield_ratio().unwrap() - 13.0).abs() < 1e-6);
        assert_eq!(note.yield_ratio_formatted().as_deref(), Some("1 : 13.0"));
        assert_eq!(format_signed_diff_g(metrics.coffee_diff_g), "+0.5g");
        assert_eq!(format_duration_mmss(165), "02:45");

        let bad_overall = CuppingNote::from_create_request(
            CreateCuppingNoteRequest {
                recipe_id: recipe.id,
                brewed_at: None,
                consumed_date: None,
                bean_id: None,
                bean_name: "Kenya".to_string(),
                roastery: None,
                roast_date: None,
                roast_level: RoastLevel::Light,
                actual_grinder: None,
                actual_filter: None,
                grinder_setting: "22".to_string(),
                actual_micron: None,
                water_temp_c: 93.0,
                total_time_sec: None,
                actual_coffee_g: 15.0,
                actual_water_g: 240.0,
                actual_yield_g: None,
                tds_percent: None,
                scores: CuppingScores {
                    overall_score: 105.0,
                    ..CuppingScores::default()
                },
                tasting_notes: None,
                cupping_memo: None,
            },
            now,
        );
        assert!(matches!(
            bad_overall,
            Err(CoreError::InvalidOverallScore { .. })
        ));
    }

    #[test]
    fn equipment_and_bean_validation_and_lww_merge() {
        let t0 = sample_time();
        let t1 = t0 + Duration::seconds(30);

        let eq = EquipmentItem::from_create_request(
            CreateEquipmentRequest {
                kind: EquipmentKind::Dripper,
                name: "Hario Switch 02".to_string(),
                is_switch: true,
                dripper_shape: Some(DripperShape::Hybrid),
                filter_shape: Some(FilterShape::Cone), // ignored for dripper
                grinder_calibration: None,
                memo: None,
            },
            t0,
        )
        .unwrap();
        assert!(eq.is_switch);
        assert_eq!(eq.dripper_shape, Some(DripperShape::Hybrid));
        assert!(eq.filter_shape.is_none());

        let grinder = EquipmentItem::from_create_request(
            CreateEquipmentRequest {
                kind: EquipmentKind::Grinder,
                name: "Comandante C40".to_string(),
                is_switch: true, // ignored for non-dripper
                dripper_shape: Some(DripperShape::Cone),
                filter_shape: Some(FilterShape::Cone),
                grinder_calibration: None,
                memo: None,
            },
            t0,
        )
        .unwrap();
        assert!(!grinder.is_switch);
        assert!(grinder.dripper_shape.is_none());
        assert!(grinder.filter_shape.is_none());

        let bad_bean = Bean::from_create_request(
            CreateBeanRequest {
                name: "Geisha".to_string(),
                roast_date: Some("25-12-2026".to_string()),
                roast_level: Some(RoastLevel::Light),
                ..CreateBeanRequest::default()
            },
            t0,
        );
        assert!(matches!(bad_bean, Err(CoreError::InvalidDateFormat { .. })));

        let bean_local = Bean::from_create_request(
            CreateBeanRequest {
                name: "Geisha".to_string(),
                bean_type: BeanType::Single,
                blend_components: Vec::new(),
                roastery: Some("Roaster A".to_string()),
                roast_date: Some("2026-12-20".to_string()),
                roast_level: Some(RoastLevel::Light),
                flavor_notes: Some("Jasmine, bergamot".to_string()),
                memo: Some("Rest 7 days".to_string()),
                acidity: Some(4.5),
                body: Some(2.5),
                fermentation: Some(1.0),
                recommended_degassing_date: Some("2026-12-27".to_string()),
                is_archived: false,
                image_data_url: Some("data:image/png;base64,AAAA".to_string()),
                purchase_url: Some("https://example.com/geisha".to_string()),
                region: Some("Boquete".to_string()),
                farm: Some("Esmeralda".to_string()),
                washing_station: None,
                producer: Some("Peterson".to_string()),
                altitude: Some("1800m".to_string()),
                ..CreateBeanRequest::default()
            },
            t0,
        )
        .unwrap();
        assert!(bean_local.has_detail_info());
        assert_eq!(bean_local.days_since_roast(t0.date_naive()), Some(5));
        assert_eq!(bean_local.days_until_degassing(t0.date_naive()), Some(2));
        let mut bean_remote = bean_local.clone();
        bean_remote.roastery = Some("Roaster A Updated".to_string());
        bean_remote.updated_at = t1;

        let local = SyncSnapshot {
            schema_version: SyncSnapshot::CURRENT_SCHEMA_VERSION,
            exported_at: t0,
            recipes: Vec::new(),
            cupping_notes: Vec::new(),
            equipment: vec![eq.clone()],
            beans: vec![bean_local],
            roasteries: Vec::new(),
        };
        let remote = SyncSnapshot {
            schema_version: SyncSnapshot::CURRENT_SCHEMA_VERSION,
            exported_at: t1,
            recipes: Vec::new(),
            cupping_notes: Vec::new(),
            equipment: vec![grinder],
            beans: vec![bean_remote],
            roasteries: Vec::new(),
        };

        let (merged, report) = merge_lww(&local, &remote);
        assert_eq!(report.equipment_total, 2);
        assert_eq!(report.beans_total, 1);
        assert_eq!(report.beans_updated_from_remote, 1);
        assert_eq!(
            merged.beans[0].roastery.as_deref(),
            Some("Roaster A Updated")
        );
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
        recipe_tie_local.is_deleted = false;

        let local = SyncSnapshot {
            schema_version: 2,
            exported_at: t0,
            recipes: vec![recipe_local.clone(), recipe_tie_local.clone()],
            cupping_notes: Vec::new(),
            equipment: Vec::new(),
            beans: Vec::new(),
            roasteries: Vec::new(),
        };
        let remote = SyncSnapshot {
            schema_version: 2,
            exported_at: t1,
            recipes: vec![recipe_remote, recipe_tie_remote],
            cupping_notes: Vec::new(),
            equipment: Vec::new(),
            beans: Vec::new(),
            roasteries: Vec::new(),
        };

        let (merged, report) = merge_lww(&local, &remote);
        assert_eq!(report.recipes_total, 2);
        assert_eq!(report.recipes_updated_from_remote, 2);
        assert_eq!(
            merged
                .recipes
                .iter()
                .find(|r| r.id == recipe_local.id)
                .unwrap()
                .name,
            "Remote Newer Name"
        );
        assert!(
            merged
                .recipes
                .iter()
                .find(|r| r.id == recipe_tie_local.id)
                .unwrap()
                .is_deleted
        );
    }

    #[test]
    fn roast_and_equipment_round_trip() {
        for level in RoastLevel::all() {
            assert_eq!(level.as_str().parse::<RoastLevel>().unwrap(), level);
        }
        for kind in EquipmentKind::all() {
            assert_eq!(kind.as_str().parse::<EquipmentKind>().unwrap(), kind);
        }
        for shape in DripperShape::all() {
            assert_eq!(shape.as_str().parse::<DripperShape>().unwrap(), shape);
        }
        for shape in FilterShape::all() {
            assert_eq!(shape.as_str().parse::<FilterShape>().unwrap(), shape);
        }
    }

    #[test]
    fn dripper_filter_compatibility_and_bean_validation_rules() {
        assert!(DripperShape::Cone.accepts_filter(Some(FilterShape::Cone)));
        assert!(!DripperShape::Cone.accepts_filter(Some(FilterShape::FlatBottom)));
        assert!(!DripperShape::Cone.accepts_filter(None));

        assert!(DripperShape::FlatBottom.accepts_filter(Some(FilterShape::FlatBottom)));
        assert!(!DripperShape::FlatBottom.accepts_filter(Some(FilterShape::Cone)));

        assert!(DripperShape::Hybrid.accepts_filter(Some(FilterShape::Cone)));
        assert!(DripperShape::Hybrid.accepts_filter(Some(FilterShape::FlatBottom)));
        assert!(!DripperShape::Hybrid.accepts_filter(None));

        let now = sample_time();
        let bad_rating = Bean::from_create_request(
            CreateBeanRequest {
                name: "Bad Rating".to_string(),
                acidity: Some(5.5),
                ..CreateBeanRequest::default()
            },
            now,
        );
        assert!(matches!(
            bad_rating,
            Err(CoreError::InvalidBeanRating {
                field: "bean.acidity",
                value
            }) if (value - 5.5).abs() < 1e-6
        ));

        let non_half_rating = Bean::from_create_request(
            CreateBeanRequest {
                name: "Non Half Rating".to_string(),
                body: Some(2.3),
                ..CreateBeanRequest::default()
            },
            now,
        );
        assert!(matches!(
            non_half_rating,
            Err(CoreError::InvalidBeanRating {
                field: "bean.body",
                value
            }) if (value - 2.3).abs() < 1e-6
        ));

        let zero_rating = Bean::from_create_request(
            CreateBeanRequest {
                name: "Zero Rating".to_string(),
                fermentation: Some(0.0),
                ..CreateBeanRequest::default()
            },
            now,
        );
        assert!(matches!(
            zero_rating,
            Err(CoreError::InvalidBeanRating {
                field: "bean.fermentation",
                value
            }) if value.abs() < 1e-6
        ));

        let valid_half = Bean::from_create_request(
            CreateBeanRequest {
                name: "Valid Half Step".to_string(),
                acidity: Some(0.5),
                body: Some(3.5),
                fermentation: Some(4.5),
                ..CreateBeanRequest::default()
            },
            now,
        );
        assert!(valid_half.is_ok());

        // Blend ratio validation (must sum to 100%)
        let good_blend = Bean::from_create_request(
            CreateBeanRequest {
                name: "House Blend".to_string(),
                bean_type: BeanType::Blend,
                blend_components: vec![
                    BlendComponent {
                        origin_name: "Ethiopia".to_string(),
                        percentage: 60.0,
                    },
                    BlendComponent {
                        origin_name: "Colombia".to_string(),
                        percentage: 40.0,
                    },
                ],
                ..CreateBeanRequest::default()
            },
            now,
        );
        assert!(good_blend.is_ok());
        assert!(good_blend.unwrap().has_detail_info());

        let bad_blend = Bean::from_create_request(
            CreateBeanRequest {
                name: "Bad Blend".to_string(),
                bean_type: BeanType::Blend,
                blend_components: vec![
                    BlendComponent {
                        origin_name: "Brazil".to_string(),
                        percentage: 50.0,
                    },
                    BlendComponent {
                        origin_name: "Guatemala".to_string(),
                        percentage: 40.0,
                    },
                ],
                ..CreateBeanRequest::default()
            },
            now,
        );
        assert!(matches!(
            bad_blend,
            Err(CoreError::InvalidBlendRatio { total }) if (total - 90.0).abs() < 1e-6
        ));

        let single_clears = Bean::from_create_request(
            CreateBeanRequest {
                name: "Single Clears".to_string(),
                bean_type: BeanType::Single,
                blend_components: vec![BlendComponent {
                    origin_name: "Kenya".to_string(),
                    percentage: 100.0,
                }],
                ..CreateBeanRequest::default()
            },
            now,
        )
        .unwrap();
        assert!(single_clears.blend_components.is_empty());

        // Legacy CuppingScores JSON without aroma/body defaults both to 3.0
        let legacy: CuppingScores = serde_json::from_str(
            r#"{"acidity":4.0,"sweetness":3.5,"bitterness":2.0,"overall_score":86.0}"#,
        )
        .unwrap();
        assert!((legacy.aroma - 3.0).abs() < 1e-6);
        assert!((legacy.body - 3.0).abs() < 1e-6);

        // NoteSortBy round-trip
        for sort in NoteSortBy::all() {
            assert_eq!(sort.as_str().parse::<NoteSortBy>().unwrap(), sort);
        }

        let bad_degas = Bean::from_create_request(
            CreateBeanRequest {
                name: "Bad Degas".to_string(),
                recommended_degassing_date: Some("2026/12/30".to_string()),
                ..CreateBeanRequest::default()
            },
            now,
        );
        assert!(matches!(
            bad_degas,
            Err(CoreError::InvalidDateFormat {
                field: "bean.recommended_degassing_date",
                ..
            })
        ));

        let bad_yield = Recipe::from_create_request(
            CreateRecipeRequest {
                name: "Bad Yield".to_string(),
                grinder: None,
                dripper: "V60".to_string(),
                filter: None,
                brew_style: BrewStyle::Hot,
                recipe_category: RecipeCategory::Filter,
                additives: Vec::new(),
                ice_g: None,
                is_switch_dripper: false,
                grind: GrindSpec::default(),
                water_temp_min_c: None,
                water_temp_max_c: None,
                ref_coffee_g: 15.0,
                ref_yield_g: Some(-10.0),
                ref_yield_max_g: None,
                total_time_min_sec: None,
                total_time_max_sec: None,
                pours: vec![simple_pour(1, 240.0, 0)],
                description: None,
                water_recommendation: None,
                memo: None,
            },
            now,
        );
        assert!(matches!(
            bad_yield,
            Err(CoreError::NonPositiveValue {
                field: "ref_yield_g",
                ..
            })
        ));
    }

    #[test]
    fn roastery_validation_update_soft_delete_and_lww_merge() {
        let now = sample_time();
        assert!(matches!(
            Roastery::from_create_request(
                CreateRoasteryRequest {
                    name: "   ".to_string()
                },
                now
            ),
            Err(CoreError::EmptyField {
                field: "roastery.name"
            })
        ));

        let mut r = Roastery::from_create_request(
            CreateRoasteryRequest {
                name: "  Momos Coffee  ".to_string(),
            },
            now,
        )
        .unwrap();
        assert_eq!(r.name, "Momos Coffee");

        let t2 = now + Duration::seconds(10);
        r.apply_update(
            UpdateRoasteryRequest {
                name: "Momos Busan".to_string(),
            },
            t2,
        )
        .unwrap();
        assert_eq!(r.name, "Momos Busan");
        assert_eq!(r.updated_at, t2);

        let mut local = SyncSnapshot::empty(now);
        local.roasteries.push(r.clone());

        let mut remote = SyncSnapshot::empty(t2);
        let mut deleted = r.clone();
        deleted.soft_delete(t2);
        remote.roasteries.push(deleted);

        let (merged, report) = merge_lww(&local, &remote);
        assert_eq!(report.roasteries_total, 1);
        assert_eq!(report.roasteries_updated_from_remote, 1);
        assert!(merged.roasteries[0].is_deleted);
    }

    #[test]
    fn recipe_yield_range_validation_formatting_and_diff() {
        let now = sample_time();
        let bad = Recipe::from_create_request(
            CreateRecipeRequest {
                name: "Bad Yield Range".to_string(),
                grinder: None,
                dripper: "V60".to_string(),
                filter: None,
                brew_style: BrewStyle::Hot,
                recipe_category: RecipeCategory::Filter,
                additives: Vec::new(),
                ice_g: None,
                is_switch_dripper: false,
                grind: GrindSpec::default(),
                water_temp_min_c: None,
                water_temp_max_c: None,
                ref_coffee_g: 16.0,
                ref_yield_g: Some(230.0),
                ref_yield_max_g: Some(200.0),
                total_time_min_sec: None,
                total_time_max_sec: None,
                pours: vec![simple_pour(1, 240.0, 0)],
                description: None,
                water_recommendation: None,
                memo: None,
            },
            now,
        );
        assert!(matches!(
            bad,
            Err(CoreError::InvalidRange {
                field: "ref_yield_g"
            })
        ));

        let recipe = Recipe::from_create_request(
            CreateRecipeRequest {
                name: "Range Recipe".to_string(),
                grinder: None,
                dripper: "V60".to_string(),
                filter: None,
                brew_style: BrewStyle::Hot,
                recipe_category: RecipeCategory::Filter,
                additives: Vec::new(),
                ice_g: None,
                is_switch_dripper: false,
                grind: GrindSpec::default(),
                water_temp_min_c: Some(90.0),
                water_temp_max_c: Some(93.0),
                ref_coffee_g: 16.0,
                ref_yield_g: Some(200.0),
                ref_yield_max_g: Some(220.0),
                total_time_min_sec: None,
                total_time_max_sec: None,
                pours: vec![simple_pour(1, 240.0, 0)],
                description: None,
                water_recommendation: None,
                memo: None,
            },
            now,
        )
        .unwrap();

        assert_eq!(
            recipe.ref_yield_range_formatted().as_deref(),
            Some("200~220g")
        );
        assert_eq!(
            recipe.ref_yield_ratio_formatted().as_deref(),
            Some("1 : 12.5~13.8")
        );
        assert_eq!(recipe.ref_yield_diff_g(195.0), Some(-5.0));
        assert_eq!(recipe.ref_yield_diff_g(210.0), Some(0.0));
        assert_eq!(recipe.ref_yield_diff_g(228.0), Some(8.0));
    }

    #[test]
    fn recipe_total_time_validation_and_formatting() {
        let now = sample_time();
        let make_req = |min_s, max_s| CreateRecipeRequest {
            name: "Total Time Test".to_string(),
            grinder: None,
            dripper: "V60".to_string(),
            filter: None,
            brew_style: BrewStyle::Hot,
            recipe_category: RecipeCategory::Filter,
            additives: Vec::new(),
            ice_g: None,
            is_switch_dripper: false,
            grind: GrindSpec::default(),
            water_temp_min_c: None,
            water_temp_max_c: None,
            ref_coffee_g: 15.0,
            ref_yield_g: None,
            ref_yield_max_g: None,
            total_time_min_sec: min_s,
            total_time_max_sec: max_s,
            pours: vec![simple_pour(1, 240.0, 0)],
            description: None,
            water_recommendation: None,
            memo: None,
        };

        let single = Recipe::from_create_request(make_req(Some(150), None), now).unwrap();
        assert_eq!(single.total_time_formatted().as_deref(), Some("02:30"));

        let equal_range = Recipe::from_create_request(make_req(Some(150), Some(150)), now).unwrap();
        assert_eq!(equal_range.total_time_formatted().as_deref(), Some("02:30"));

        let range = Recipe::from_create_request(make_req(Some(140), Some(165)), now).unwrap();
        assert_eq!(range.total_time_formatted().as_deref(), Some("02:20~02:45"));

        let unset = Recipe::from_create_request(make_req(None, None), now).unwrap();
        assert_eq!(unset.total_time_formatted(), None);

        let zero = Recipe::from_create_request(make_req(Some(0), None), now);
        assert!(matches!(
            zero,
            Err(CoreError::NonPositiveValue {
                field: "total_time_sec",
                ..
            })
        ));

        let bad_range = Recipe::from_create_request(make_req(Some(180), Some(150)), now);
        assert!(matches!(
            bad_range,
            Err(CoreError::InvalidRange {
                field: "total_time_sec"
            })
        ));
    }

    #[test]
    fn recipe_hot_and_iced_ice_weight_and_ratio() {
        for style in BrewStyle::all() {
            assert_eq!(style.as_str().parse::<BrewStyle>().unwrap(), style);
        }
        assert_eq!("ice".parse::<BrewStyle>().unwrap(), BrewStyle::Iced);

        let now = sample_time();
        let make_req = |brew_style, ice_g| CreateRecipeRequest {
            name: "Style Test".to_string(),
            grinder: None,
            dripper: "V60".to_string(),
            filter: None,
            brew_style,
            recipe_category: RecipeCategory::Filter,
            additives: Vec::new(),
            ice_g,
            is_switch_dripper: false,
            grind: GrindSpec::default(),
            water_temp_min_c: None,
            water_temp_max_c: None,
            ref_coffee_g: 16.0,
            ref_yield_g: None,
            ref_yield_max_g: None,
            total_time_min_sec: None,
            total_time_max_sec: None,
            pours: vec![
                simple_pour(1, 40.0, 40),
                simple_pour(2, 60.0, 40),
                simple_pour(3, 60.0, 0),
            ],
            description: None,
            water_recommendation: None,
            memo: None,
        };

        let hot_clears_ice =
            Recipe::from_create_request(make_req(BrewStyle::Hot, Some(100.0)), now).unwrap();
        assert_eq!(hot_clears_ice.ice_g, None);
        assert!((hot_clears_ice.effective_ice_g() - 0.0).abs() < 1e-6);
        assert!((hot_clears_ice.ref_total_liquid_g() - 160.0).abs() < 1e-6);
        assert_eq!(hot_clears_ice.ref_ratio_formatted(), "1 : 10.0");

        let iced =
            Recipe::from_create_request(make_req(BrewStyle::Iced, Some(100.0)), now).unwrap();
        assert_eq!(iced.brew_style, BrewStyle::Iced);
        assert_eq!(iced.ice_g, Some(100.0));
        assert!((iced.ref_total_water_g() - 160.0).abs() < 1e-6);
        assert!((iced.effective_ice_g() - 100.0).abs() < 1e-6);
        assert!((iced.ref_total_liquid_g() - 260.0).abs() < 1e-6);
        assert_eq!(iced.ref_ratio_formatted(), "1 : 16.2");

        let iced_no_ice =
            Recipe::from_create_request(make_req(BrewStyle::Iced, None), now).unwrap();
        assert_eq!(iced_no_ice.ice_g, None);
        assert_eq!(iced_no_ice.ref_ratio_formatted(), "1 : 10.0");

        let zero_ice = Recipe::from_create_request(make_req(BrewStyle::Iced, Some(0.0)), now);
        assert!(matches!(
            zero_ice,
            Err(CoreError::NonPositiveValue { field: "ice_g", .. })
        ));

        let neg_ice = Recipe::from_create_request(make_req(BrewStyle::Iced, Some(-10.0)), now);
        assert!(matches!(
            neg_ice,
            Err(CoreError::NonPositiveValue { field: "ice_g", .. })
        ));
    }

    #[test]
    fn sync_trigger_mode_and_quota_guard_lifecycle() {
        for mode in SyncTriggerMode::all() {
            assert_eq!(mode.as_str().parse::<SyncTriggerMode>().unwrap(), mode);
        }
        assert!(matches!(
            "invalid".parse::<SyncTriggerMode>(),
            Err(CoreError::InvalidSyncTriggerMode { .. })
        ));

        let mut quota = SyncQuotaState::default();
        assert!(!quota.is_blocked_for_date("2026-12-26"));

        quota.record_quota_exceeded("2026-12-26", 429, "Too Many Requests");
        assert!(quota.is_blocked_for_date("2026-12-26"));
        assert!(!quota.is_blocked_for_date("2026-12-27"));

        quota.approve_override_for_date("2026-12-26");
        assert!(!quota.is_blocked_for_date("2026-12-26"));
        assert!(quota.is_override_active_for_date("2026-12-26"));

        // Recording another same-day 403 preserves explicit override for that day.
        quota.record_quota_exceeded("2026-12-26", 403, "Quota exceeded");
        assert_eq!(quota.last_error_status, Some(403));
        assert!(!quota.is_blocked_for_date("2026-12-26"));

        // Moving to the next calendar day clears stale pause & override flags.
        quota.clear_stale_dates("2026-12-27");
        assert!(quota.paused_date.is_none());
        assert!(quota.override_approved_date.is_none());
        assert!(quota.last_error_status.is_none());
    }

    #[test]
    fn recipe_next_pour_interval_and_total_time_auto_reconciliation() {
        let now = sample_time();
        let make = |pours, min_s, max_s| {
            Recipe::from_create_request(
                CreateRecipeRequest {
                    name: "Interval Test".to_string(),
                    grinder: None,
                    dripper: "V60".to_string(),
                    filter: None,
                    brew_style: BrewStyle::Hot,
                    recipe_category: RecipeCategory::Filter,
                    additives: Vec::new(),
                    ice_g: None,
                    is_switch_dripper: false,
                    grind: GrindSpec::default(),
                    water_temp_min_c: None,
                    water_temp_max_c: None,
                    ref_coffee_g: 16.0,
                    ref_yield_g: None,
                    ref_yield_max_g: None,
                    total_time_min_sec: min_s,
                    total_time_max_sec: max_s,
                    pours,
                    description: None,
                    water_recommendation: None,
                    memo: None,
                },
                now,
            )
            .unwrap()
        };

        // 1. All intervals filled, total time empty -> auto-fill total time
        let auto_total = make(
            vec![
                simple_pour(1, 90.0, 40),
                simple_pour(2, 80.0, 40),
                simple_pour(3, 80.0, 60),
            ],
            None,
            None,
        );
        assert_eq!(auto_total.total_time_min_sec, Some(140));
        assert_eq!(auto_total.total_time_formatted().as_deref(), Some("02:20"));
        let sched = auto_total.cumulative_water_schedule();
        assert_eq!(
            sched.iter().map(|p| p.start_sec).collect::<Vec<_>>(),
            vec![0, 40, 80]
        );

        // 2. Total time entered, last interval empty (0) -> auto-fill last wait
        let auto_last = make(
            vec![
                simple_pour(1, 90.0, 40),
                simple_pour(2, 80.0, 40),
                simple_pour(3, 80.0, 0),
            ],
            Some(140),
            None,
        );
        assert_eq!(auto_last.pours[2].interval_sec, 60);
        assert_eq!(auto_last.intervals_total_sec(), Some(140));

        // 3. Range total time entered, last interval 0 -> fill from min total time
        let auto_range = make(
            vec![
                simple_pour(1, 80.0, 35),
                simple_pour(2, 120.0, 50),
                simple_pour(3, 100.0, 15),
                simple_pour(4, 60.0, 0),
            ],
            Some(210),
            Some(240),
        );
        assert_eq!(auto_range.pours[3].interval_sec, 110);

        // 4. Single pour with total time -> wait equals total time
        let single = make(vec![simple_pour(1, 240.0, 0)], Some(150), None);
        assert_eq!(single.pours[0].interval_sec, 150);

        // 5. Neither final wait nor total time specified -> both remain unset
        let unset = make(
            vec![
                simple_pour(1, 90.0, 40),
                simple_pour(2, 80.0, 40),
                simple_pour(3, 80.0, 0),
            ],
            None,
            None,
        );
        assert_eq!(unset.pours[2].interval_sec, 0);
        assert_eq!(unset.total_time_min_sec, None);
        assert_eq!(unset.intervals_total_sec(), None);
        assert_eq!(unset.pour_summary(), "3차 | 물: 90-80-80g | 간격: 40-40초");
    }

    #[test]
    fn db_import_mode_counts_and_snapshot_validation() {
        for mode in DbImportMode::all() {
            assert_eq!(mode.as_str().parse::<DbImportMode>().unwrap(), mode);
        }
        assert!(matches!(
            "unknown".parse::<DbImportMode>(),
            Err(CoreError::InvalidImportMode { .. })
        ));

        let now = sample_time();
        let recipe = sample_recipe(now);
        let mut deleted_recipe = sample_recipe(now);
        deleted_recipe.soft_delete(now);

        let note = CuppingNote::from_create_request(
            CreateCuppingNoteRequest {
                recipe_id: recipe.id,
                brewed_at: Some(now),
                consumed_date: None,
                bean_id: None,
                bean_name: "Kenya AA".to_string(),
                roastery: None,
                roast_date: None,
                roast_level: RoastLevel::Light,
                actual_grinder: None,
                actual_filter: None,
                grinder_setting: "24 clicks".to_string(),
                actual_micron: None,
                water_temp_c: 93.0,
                total_time_sec: None,
                actual_coffee_g: 16.0,
                actual_water_g: 240.0,
                actual_yield_g: None,
                tds_percent: None,
                scores: CuppingScores::default(),
                tasting_notes: None,
                cupping_memo: None,
            },
            now,
        )
        .unwrap();

        let mut snap = SyncSnapshot::empty(now);
        snap.recipes.push(recipe.clone());
        snap.recipes.push(deleted_recipe);
        snap.cupping_notes.push(note.clone());

        let counts = snap.counts();
        assert_eq!(counts.recipes, 1);
        assert_eq!(counts.cupping_notes, 1);
        assert_eq!(counts.tombstones, 1);
        assert!(snap.validate_schema_and_entities().is_ok());
        assert!(snap.validate_referential_integrity().is_ok());

        // Unsupported schema versions
        let mut bad_zero = snap.clone();
        bad_zero.schema_version = 0;
        assert!(matches!(
            bad_zero.validate_schema_and_entities(),
            Err(CoreError::UnsupportedSnapshotSchema { version: 0, .. })
        ));

        let mut bad_future = snap.clone();
        bad_future.schema_version = 99;
        assert!(matches!(
            bad_future.validate_schema_and_entities(),
            Err(CoreError::UnsupportedSnapshotSchema { version: 99, .. })
        ));

        // Invalid active entity rejected
        let mut bad_entity = snap.clone();
        bad_entity.recipes[0].ref_coffee_g = -5.0;
        assert!(matches!(
            bad_entity.validate_schema_and_entities(),
            Err(CoreError::NonPositiveValue {
                field: "ref_coffee_g",
                ..
            })
        ));

        // Orphan cupping note rejected
        let mut orphan_snap = SyncSnapshot::empty(now);
        orphan_snap.cupping_notes.push(note);
        assert!(matches!(
            orphan_snap.validate_referential_integrity(),
            Err(CoreError::OrphanCuppingNote { .. })
        ));
    }

    #[test]
    fn tds_extraction_yield_calculation_and_formatting() {
        // 235 * 1.38 / 16 = 20.26875 -> 20.27%
        let ey = calculate_extraction_yield(235.0, 1.38, 16.0).unwrap();
        assert!((ey - 20.27).abs() < 1e-6);
        assert_eq!(format_extraction_yield(ey), "20.27%");

        // Trailing zero on 2nd decimal drops to 1 decimal place
        assert_eq!(format_extraction_yield(20.30), "20.3%");
        assert_eq!(format_extraction_yield(20.00), "20.0%");
        assert_eq!(format_extraction_yield(20.304), "20.3%");
        assert_eq!(format_extraction_yield(20.35), "20.35%");

        // Invalid inputs return None
        assert!(calculate_extraction_yield(0.0, 1.3, 15.0).is_none());
        assert!(calculate_extraction_yield(200.0, 0.0, 15.0).is_none());
        assert!(calculate_extraction_yield(200.0, 105.0, 15.0).is_none());
        assert!(calculate_extraction_yield(200.0, 1.3, -15.0).is_none());

        let now = sample_time();
        let recipe = sample_recipe(now);
        let mut note = CuppingNote::from_create_request(
            CreateCuppingNoteRequest {
                recipe_id: recipe.id,
                brewed_at: Some(now),
                consumed_date: None,
                bean_id: None,
                bean_name: "Kenya".to_string(),
                roastery: None,
                roast_date: None,
                roast_level: RoastLevel::Light,
                actual_grinder: None,
                actual_filter: None,
                grinder_setting: "22".to_string(),
                actual_micron: None,
                water_temp_c: 93.0,
                total_time_sec: None,
                actual_coffee_g: 15.0,
                actual_water_g: 240.0,
                actual_yield_g: Some(200.0),
                tds_percent: Some(1.5),
                scores: CuppingScores::default(),
                tasting_notes: None,
                cupping_memo: None,
            },
            now,
        )
        .unwrap();
        // 200 * 1.5 / 15 = 20.0
        assert_eq!(note.extraction_yield_percent, Some(20.0));
        assert_eq!(
            format_extraction_yield(note.effective_extraction_yield().unwrap()),
            "20.0%"
        );

        // Clearing TDS clears stored extraction yield
        note.apply_update(
            UpdateCuppingNoteRequest {
                recipe_id: note.recipe_id,
                brewed_at: note.brewed_at,
                consumed_date: note.consumed_date.clone(),
                bean_id: note.bean_id,
                bean_name: note.bean_name.clone(),
                roastery: note.roastery.clone(),
                roast_date: note.roast_date.clone(),
                roast_level: note.roast_level,
                actual_grinder: note.actual_grinder.clone(),
                actual_filter: note.actual_filter.clone(),
                grinder_setting: note.grinder_setting.clone(),
                actual_micron: note.actual_micron,
                water_temp_c: note.water_temp_c,
                total_time_sec: note.total_time_sec,
                actual_coffee_g: note.actual_coffee_g,
                actual_water_g: note.actual_water_g,
                actual_yield_g: note.actual_yield_g,
                tds_percent: None,
                scores: note.scores,
                tasting_notes: note.tasting_notes.clone(),
                cupping_memo: note.cupping_memo.clone(),
            },
            now,
        )
        .unwrap();
        assert_eq!(note.extraction_yield_percent, None);
    }

    #[test]
    fn coe_scoring_system_calculation_validation_and_backward_compat() {
        for sys in ScoreSystem::all() {
            assert_eq!(sys.as_str().parse::<ScoreSystem>().unwrap(), sys);
        }

        let coe = CoeScores {
            clean_cup: 7.0,
            sweetness: 6.5,
            acidity: 7.0,
            mouthfeel: 6.0,
            flavor: 7.0,
            aftertaste: 6.5,
            balance: 6.5,
            overall: 6.0,
        };
        assert!(coe.validate().is_ok());
        // 36 + (7+6.5+7+6+7+6.5+6.5+6) = 36 + 52.5 = 88.5
        assert!((coe.total_score() - 88.5).abs() < 1e-6);
        assert_eq!(coe.as_axes().len(), 8);
        assert_eq!(CoeScores::criteria_descriptions().len(), 8);

        let mut scores = CuppingScores::from_coe(coe);
        assert_eq!(scores.system, ScoreSystem::Coe);
        assert!((scores.overall_score - 88.5).abs() < 1e-6);
        assert!(scores.validate().is_ok());

        // Switching back to Standard strips CoE payload
        scores.system = ScoreSystem::Standard;
        scores.normalize();
        assert!(scores.coe.is_none());

        // Out-of-range CoE criterion fails validation
        let mut bad_coe = coe;
        bad_coe.acidity = 8.5;
        assert!(matches!(
            bad_coe.validate(),
            Err(CoreError::InvalidCoeScore {
                field: "acidity",
                ..
            })
        ));

        // Pre-v0.2.6 JSON deserializes as ScoreSystem::Standard with coe: None
        let legacy: CuppingScores = serde_json::from_str(
            r#"{"aroma":4.0,"acidity":4.5,"sweetness":4.0,"bitterness":2.0,"body":3.5,"overall_score":87.0}"#,
        )
        .unwrap();
        assert_eq!(legacy.system, ScoreSystem::Standard);
        assert!(legacy.coe.is_none());
        assert!((legacy.overall_score - 87.0).abs() < 1e-6);
    }

    #[test]
    fn v030_recipe_description_water_rec_flow_rate_and_timer_plan() {
        let now = sample_time();
        assert_eq!("center".parse::<PourMethod>().unwrap(), PourMethod::Center);
        assert_eq!(
            "서클푸어".parse::<PourMethod>().unwrap(),
            PourMethod::Circle
        );
        assert_eq!(
            WaterRecommendation {
                kind: WaterRecommendationKind::Ppm,
                value: "80".to_string(),
            }
            .formatted(),
            "80 ppm"
        );
        assert_eq!(
            WaterRecommendation {
                kind: WaterRecommendationKind::Ppm,
                value: "80 ppm".to_string(),
            }
            .formatted(),
            "80 ppm"
        );
        assert_eq!(
            WaterRecommendation {
                kind: WaterRecommendationKind::Blend,
                value: "평창수 8 : 딥스 골드 2".to_string(),
            }
            .formatted(),
            "평창수 8 : 딥스 골드 2"
        );

        let recipe = Recipe::from_create_request(
            CreateRecipeRequest {
                name: "Switch Flow Test".to_string(),
                grinder: Some("C40".to_string()),
                dripper: "Hario Switch".to_string(),
                filter: Some("Cafec T-90".to_string()),
                brew_style: BrewStyle::Hot,
                recipe_category: RecipeCategory::Filter,
                additives: Vec::new(),
                ice_g: None,
                is_switch_dripper: true,
                grind: GrindSpec::default(),
                water_temp_min_c: Some(92.0),
                water_temp_max_c: None,
                ref_coffee_g: 15.0,
                ref_yield_g: None,
                ref_yield_max_g: None,
                total_time_min_sec: None,
                total_time_max_sec: None,
                pours: vec![
                    PourStep {
                        step_order: 1,
                        water_g: 60.0,
                        interval_sec: 45,
                        agitate: false,
                        agitation_note: None,
                        switch_state: Some(SwitchState::Open),
                        switch_open_after_sec: None,
                        water_temp_c: Some(93.0),
                        flow_rate_g_per_sec: Some(6.0), // 10s pour + 35s wait
                        pour_method: Some(PourMethod::Circle),
                    },
                    PourStep {
                        step_order: 2,
                        water_g: 100.0,
                        interval_sec: 60,
                        agitate: false,
                        agitation_note: None,
                        switch_state: Some(SwitchState::Closed),
                        switch_open_after_sec: Some(40), // closed 45..85, open 85..105
                        water_temp_c: Some(88.0),
                        flow_rate_g_per_sec: Some(10.0), // 10s pour + 50s wait
                        pour_method: Some(PourMethod::Center),
                    },
                ],
                description: Some("  Clean  \n  hybrid switch  ".to_string()),
                water_recommendation: Some(WaterRecommendation {
                    kind: WaterRecommendationKind::Blend,
                    value: "평창수 8 : 딥스 골드 2".to_string(),
                }),
                memo: Some("Line 1\nLine 2".to_string()),
            },
            now,
        )
        .unwrap();

        assert_eq!(recipe.description.as_deref(), Some("Clean hybrid switch"));
        assert_eq!(recipe.memo.as_deref(), Some("Line 1\nLine 2"));

        let plan = recipe.build_timer_plan();
        assert!(plan.has_flow_rates);
        assert!(plan.is_switch_dripper);
        assert_eq!(plan.total_duration_sec, 105);
        assert_eq!(plan.segments.len(), 4);
        assert_eq!(plan.segments[0].phase, BrewPhase::Pour);
        assert_eq!(plan.segments[0].start_sec, 0);
        assert_eq!(plan.segments[0].end_sec, 10);
        assert_eq!(plan.segments[0].pour_method, Some(PourMethod::Circle));
        assert_eq!(plan.segments[1].phase, BrewPhase::Wait);
        assert_eq!(plan.segments[1].start_sec, 10);
        assert_eq!(plan.segments[1].end_sec, 45);
        assert_eq!(plan.segments[2].phase, BrewPhase::Pour);
        assert_eq!(plan.segments[2].start_sec, 45);
        assert_eq!(plan.segments[2].end_sec, 55);
        assert_eq!(plan.segments[2].pour_method, Some(PourMethod::Center));
        assert_eq!(plan.segments[3].phase, BrewPhase::Wait);
        assert_eq!(plan.segments[3].start_sec, 55);
        assert_eq!(plan.segments[3].end_sec, 105);

        // Switch track: Open [0,45], Closed [45,85], Open [85,105]
        assert_eq!(plan.switch_intervals.len(), 3);
        assert_eq!(plan.current_switch_state(20), Some(SwitchState::Open));
        assert_eq!(plan.current_switch_state(50), Some(SwitchState::Closed));
        assert_eq!(plan.current_switch_state(90), Some(SwitchState::Open));
        assert_eq!(plan.switch_events.len(), 2);
        assert_eq!(plan.switch_events[0].at_sec, 45);
        assert_eq!(plan.switch_events[0].to_state, SwitchState::Closed);
        assert_eq!(plan.switch_events[1].at_sec, 85);
        assert_eq!(plan.switch_events[1].to_state, SwitchState::Open);

        // 10-second pre-alerts
        assert_eq!(plan.upcoming_switch_alert(34, 10), None);
        assert_eq!(
            plan.upcoming_switch_alert(35, 10),
            Some(SwitchPreAlert {
                target_state: SwitchState::Closed,
                at_sec: 45,
                seconds_remaining: 10
            })
        );
        assert_eq!(
            plan.upcoming_switch_alert(80, 10),
            Some(SwitchPreAlert {
                target_state: SwitchState::Open,
                at_sec: 85,
                seconds_remaining: 5
            })
        );
    }

    #[test]
    fn v030_bean_extended_fields_and_preferences() {
        let now = sample_time();
        let bad_harvest = Bean::from_create_request(
            CreateBeanRequest {
                name: "Bad Harvest".to_string(),
                harvest_date: Some("2026/05/01".to_string()),
                ..CreateBeanRequest::default()
            },
            now,
        );
        assert!(matches!(
            bad_harvest,
            Err(CoreError::InvalidDateFormat {
                field: "bean.harvest_date",
                ..
            })
        ));

        let bean = Bean::from_create_request(
            CreateBeanRequest {
                name: "Pink Bourbon".to_string(),
                country: Some("Colombia".to_string()),
                variety: Some("Pink Bourbon".to_string()),
                process: Some("Washed".to_string()),
                crop_lot_id: Some("LOT-2026-01".to_string()),
                crop_year: Some("2026".to_string()),
                harvest_date: Some("2026-04-12".to_string()),
                roaster_type: Some("Giesen W15A".to_string()),
                roast_lot_id: Some("R-118".to_string()),
                roast_duration: Some("09:45".to_string()),
                roast_color: Some("Agtron 68".to_string()),
                moisture: Some("10.8%".to_string()),
                bulk_density: Some("0.71 g/mL".to_string()),
                true_density: Some("1.22 g/mL".to_string()),
                avg_bean_diameter: Some("6.8mm".to_string()),
                screen_size: Some("16/18".to_string()),
                size_grade: Some("Supremo".to_string()),
                ..CreateBeanRequest::default()
            },
            now,
        )
        .unwrap();
        assert!(bean.has_detail_info());
        assert_eq!(bean.country.as_deref(), Some("Colombia"));
        assert_eq!(bean.size_grade.as_deref(), Some("Supremo"));

        let prefs = UserPreferences::default();
        assert!(prefs.bean_fields.crop_country);
        assert!(prefs.bean_fields.crop_variety);
        assert!(!prefs.bean_fields.crop_lot_id);
        assert!(!prefs.bean_fields.quality_roast_color);
        assert!(prefs.bean_fields.quality_size_grade);
        let roundtrip: UserPreferences =
            serde_json::from_str(&serde_json::to_string(&prefs).unwrap()).unwrap();
        assert_eq!(roundtrip, prefs);
    }

    #[test]
    fn v030_recipe_and_bean_sorting_custom_reorder_and_legacy_prefs() {
        let t1 = sample_time();
        let t2 = t1 + Duration::minutes(10);
        let t3 = t1 + Duration::minutes(20);

        let make_recipe = |name: &str, created: DateTime<Utc>, updated: DateTime<Utc>| {
            let mut r = Recipe::from_create_request(
                CreateRecipeRequest {
                    name: name.to_string(),
                    grinder: None,
                    dripper: "V60".to_string(),
                    filter: None,
                    brew_style: BrewStyle::Hot,
                    recipe_category: RecipeCategory::Filter,
                    additives: Vec::new(),
                    ice_g: None,
                    is_switch_dripper: false,
                    grind: GrindSpec::default(),
                    water_temp_min_c: Some(92.0),
                    water_temp_max_c: None,
                    ref_coffee_g: 15.0,
                    ref_yield_g: None,
                    ref_yield_max_g: None,
                    total_time_min_sec: None,
                    total_time_max_sec: None,
                    pours: vec![simple_pour(1, 240.0, 150)],
                    description: None,
                    water_recommendation: None,
                    memo: None,
                },
                created,
            )
            .unwrap();
            r.updated_at = updated;
            r
        };

        let r_b = make_recipe("beta", t1, t3);
        let r_a = make_recipe("Alpha", t2, t1);
        let r_c = make_recipe("gamma", t3, t2);
        let base_recipes = vec![r_b.clone(), r_a.clone(), r_c.clone()];

        let check_r = |sort: RecipeSortBy, custom: &[uuid::Uuid]| -> Vec<String> {
            let mut v = base_recipes.clone();
            sort_recipes(&mut v, sort, custom);
            v.into_iter().map(|r| r.name).collect()
        };

        assert_eq!(
            check_r(RecipeSortBy::NameAsc, &[]),
            vec!["Alpha", "beta", "gamma"]
        );
        assert_eq!(
            check_r(RecipeSortBy::NameDesc, &[]),
            vec!["gamma", "beta", "Alpha"]
        );
        assert_eq!(
            check_r(RecipeSortBy::CreatedAtDesc, &[]),
            vec!["gamma", "Alpha", "beta"]
        );
        assert_eq!(
            check_r(RecipeSortBy::CreatedAtAsc, &[]),
            vec!["beta", "Alpha", "gamma"]
        );
        assert_eq!(
            check_r(RecipeSortBy::UpdatedAtDesc, &[]),
            vec!["beta", "gamma", "Alpha"]
        );
        assert_eq!(
            check_r(RecipeSortBy::UpdatedAtAsc, &[]),
            vec!["Alpha", "gamma", "beta"]
        );
        assert_eq!(
            check_r(RecipeSortBy::Custom, &[r_c.id, r_a.id]),
            vec!["gamma", "Alpha", "beta"]
        );

        let reordered =
            reorder_custom_ids(&[r_c.id, r_b.id], &[r_c.id, r_a.id, r_b.id], r_b.id, true);
        assert_eq!(reordered, vec![r_b.id, r_a.id, r_c.id]);
        // Moving the already-first visible item up is a no-op.
        assert_eq!(
            reorder_custom_ids(&[r_b.id, r_c.id], &reordered, r_b.id, true),
            reordered
        );

        let make_bean = |name: &str, roast_date: Option<&str>, created: DateTime<Utc>| {
            Bean::from_create_request(
                CreateBeanRequest {
                    name: name.to_string(),
                    roast_date: roast_date.map(str::to_string),
                    ..CreateBeanRequest::default()
                },
                created,
            )
            .unwrap()
        };
        let b_old = make_bean("Kenya", Some("2026-12-01"), t1);
        let b_new = make_bean("Ethiopia", Some("2026-12-20"), t2);
        let b_none = make_bean("Panama", None, t3);
        let base_beans = vec![b_old.clone(), b_new.clone(), b_none.clone()];

        let check_b = |sort: BeanSortBy, custom: &[uuid::Uuid]| -> Vec<String> {
            let mut v = base_beans.clone();
            sort_beans(&mut v, sort, custom);
            v.into_iter().map(|b| b.name).collect()
        };

        assert_eq!(
            check_b(BeanSortBy::RoastDateDesc, &[]),
            vec!["Ethiopia", "Kenya", "Panama"]
        );
        assert_eq!(
            check_b(BeanSortBy::RoastDateAsc, &[]),
            vec!["Kenya", "Ethiopia", "Panama"]
        );
        assert_eq!(
            check_b(BeanSortBy::CreatedAtDesc, &[]),
            vec!["Panama", "Ethiopia", "Kenya"]
        );
        assert_eq!(
            check_b(BeanSortBy::CreatedAtAsc, &[]),
            vec!["Kenya", "Ethiopia", "Panama"]
        );
        assert_eq!(
            check_b(BeanSortBy::NameAsc, &[]),
            vec!["Ethiopia", "Kenya", "Panama"]
        );
        assert_eq!(
            check_b(BeanSortBy::NameDesc, &[]),
            vec!["Panama", "Kenya", "Ethiopia"]
        );
        assert_eq!(
            check_b(BeanSortBy::Custom, &[b_old.id, b_none.id, b_new.id]),
            vec!["Kenya", "Panama", "Ethiopia"]
        );

        let legacy_json =
            r#"{"bean_fields":{},"bean_filter":{"list_filter":"all","search_q":"Kenya"}}"#;
        let parsed: UserPreferences = serde_json::from_str(legacy_json).unwrap();
        assert_eq!(parsed.bean_filter.list_filter, "all");
        assert_eq!(parsed.bean_filter.search_q, "Kenya");
        assert!(parsed.remote_mcp_url.is_none());
    }

    #[test]
    fn ai_provider_url_port_validation_and_snippets() {
        for provider in AiProvider::all() {
            assert_eq!(provider.as_str().parse::<AiProvider>().unwrap(), provider);
        }
        assert_eq!(
            "ollama".parse::<AiProvider>().unwrap(),
            AiProvider::LocalLlm
        );
        assert_eq!(
            "claude".parse::<AiProvider>().unwrap(),
            AiProvider::Anthropic
        );
        assert_eq!("google".parse::<AiProvider>().unwrap(), AiProvider::Gemini);
        assert_eq!("chatgpt".parse::<AiProvider>().unwrap(), AiProvider::OpenAi);
        assert!("unknown".parse::<AiProvider>().is_err());

        assert!(AiProvider::Anthropic.requires_api_key());
        assert!(!AiProvider::LocalLlm.requires_api_key());
        assert!(AiProvider::LocalLlm.is_local());

        assert_eq!(
            normalize_https_remote_origin("https://coffee.example.com/").unwrap(),
            "https://coffee.example.com"
        );
        assert!(normalize_https_remote_origin("http://coffee.example.com").is_err());
        assert!(normalize_https_remote_origin("https://bad host.com").is_err());

        assert_eq!(
            normalize_local_llm_base_url("http://localhost:11434/v1/").unwrap(),
            "http://localhost:11434/v1"
        );
        assert_eq!(
            normalize_local_llm_base_url("https://llm.local:8443/v1").unwrap(),
            "https://llm.local:8443/v1"
        );
        assert!(normalize_local_llm_base_url("ftp://localhost:11434").is_err());

        assert_eq!(validate_local_mcp_port(37210).unwrap(), 37210);
        assert!(validate_local_mcp_port(80).is_err());

        let stdio = build_stdio_mcp_snippet(
            r"C:\Program Files\CofeStory\cofestory-app.exe",
            r"C:\Users\me\AppData\Roaming\io.othkkartho.cofestory\cofestory.db",
        );
        let parsed: serde_json::Value = serde_json::from_str(&stdio).unwrap();
        assert_eq!(
            parsed["mcpServers"]["cofestory"]["command"],
            r"C:\Program Files\CofeStory\cofestory-app.exe"
        );
        assert_eq!(parsed["mcpServers"]["cofestory"]["args"][0], "--mcp");
        assert_eq!(parsed["mcpServers"]["cofestory"]["args"][1], "--db");

        let http_snip = build_http_mcp_snippet("https://coffee.example.com/mcp", "httpUrl", true);
        let parsed_http: serde_json::Value = serde_json::from_str(&http_snip).unwrap();
        assert_eq!(
            parsed_http["mcpServers"]["cofestory"]["httpUrl"],
            "https://coffee.example.com/mcp"
        );
        assert!(
            parsed_http["mcpServers"]["cofestory"]["headers"]["Authorization"]
                .as_str()
                .unwrap()
                .starts_with("Bearer ")
        );

        let lan_no_auth = build_mcp_remote_bridge_snippet("http://192.168.0.10:3000/mcp", false);
        let parsed_lan_no_auth: serde_json::Value = serde_json::from_str(&lan_no_auth).unwrap();
        let lan_args = parsed_lan_no_auth["mcpServers"]["cofestory"]["args"]
            .as_array()
            .unwrap();
        assert_eq!(
            parsed_lan_no_auth["mcpServers"]["cofestory"]["command"],
            "npx"
        );
        assert_eq!(lan_args[0], "-y");
        assert_eq!(lan_args[1], "mcp-remote");
        assert_eq!(lan_args[2], "http://192.168.0.10:3000/mcp");
        assert!(lan_args.iter().any(|v| v == "--allow-http"));
        assert!(!lan_args.iter().any(|v| v == "--header"));

        let lan_with_auth = build_mcp_remote_bridge_snippet("http://192.168.0.10:3000/mcp", true);
        let parsed_lan_auth: serde_json::Value = serde_json::from_str(&lan_with_auth).unwrap();
        let lan_auth_args = parsed_lan_auth["mcpServers"]["cofestory"]["args"]
            .as_array()
            .unwrap();
        assert!(lan_auth_args.iter().any(|v| v == "--allow-http"));
        assert!(lan_auth_args.iter().any(|v| v == "--header"));
        assert!(
            lan_auth_args
                .iter()
                .any(|v| v == "Authorization: Bearer <YOUR_COFESTORY_API_TOKEN>")
        );

        let https_with_auth = build_mcp_remote_bridge_snippet("https://nas.example.com/mcp", true);
        let parsed_https_auth: serde_json::Value = serde_json::from_str(&https_with_auth).unwrap();
        let https_args = parsed_https_auth["mcpServers"]["cofestory"]["args"]
            .as_array()
            .unwrap();
        assert!(!https_args.iter().any(|v| v == "--allow-http"));
        assert!(https_args.iter().any(|v| v == "--header"));

        let dto = AiConfigDto {
            active_provider: AiProvider::LocalLlm,
            model: "llama3.2".to_string(),
            thinking_level: AiThinkingLevel::Auto,
            local_llm_base_url: DEFAULT_OLLAMA_BASE_URL.to_string(),
            local_llm_model: "llama3.2".to_string(),
            anthropic_model: AiProvider::Anthropic.default_model().to_string(),
            gemini_model: AiProvider::Gemini.default_model().to_string(),
            openai_model: AiProvider::OpenAi.default_model().to_string(),
            has_anthropic_key: true,
            has_gemini_key: false,
            has_openai_key: false,
            has_local_llm_key: false,
            read_only: false,
            local_mcp_enabled: false,
            local_mcp_port: DEFAULT_LOCAL_MCP_PORT,
            secret_storage_backend: "test".to_string(),
            runtime: AiRuntimeInfoDto::default(),
        };
        assert!(dto.is_provider_ready(AiProvider::LocalLlm));
        assert!(dto.is_provider_ready(AiProvider::Anthropic));
        assert!(!dto.is_provider_ready(AiProvider::Gemini));
        assert!(!dto.is_provider_ready(AiProvider::OpenAi));
    }

    #[test]
    fn grinder_calibration_interpolation_extrapolation_inverse_and_validation() {
        let t0 = sample_time();

        // Empty or max_clicks-only saves cleanly without micron output
        let max_only = GrinderClickCalibration {
            max_clicks: Some(60.0),
            calibration_points: vec![],
        };
        assert!(max_only.validate().is_ok());
        assert!(!max_only.is_calculable());
        assert!(max_only.micron_for_click(20.0).is_none());
        assert!(max_only.click_for_micron(600.0).is_none());

        // Non-grinder ignores calibration
        let dripper = EquipmentItem::from_create_request(
            CreateEquipmentRequest {
                kind: EquipmentKind::Dripper,
                name: "V60".to_string(),
                is_switch: false,
                dripper_shape: Some(DripperShape::Cone),
                filter_shape: None,
                grinder_calibration: Some(max_only.clone()),
                memo: None,
            },
            t0,
        )
        .unwrap();
        assert!(dripper.grinder_calibration.is_none());

        // Unsorted uniform 3 points normalize and interpolate/extrapolate accurately
        let uniform = EquipmentItem::from_create_request(
            CreateEquipmentRequest {
                kind: EquipmentKind::Grinder,
                name: "C40".to_string(),
                is_switch: false,
                dripper_shape: None,
                filter_shape: None,
                grinder_calibration: Some(GrinderClickCalibration {
                    max_clicks: Some(60.0),
                    calibration_points: vec![
                        GrinderCalibrationPoint {
                            click: 40.0,
                            micron: 1200,
                        },
                        GrinderCalibrationPoint {
                            click: 10.0,
                            micron: 300,
                        },
                        GrinderCalibrationPoint {
                            click: 25.0,
                            micron: 750,
                        },
                    ],
                }),
                memo: None,
            },
            t0,
        )
        .unwrap();
        let cal = uniform.grinder_calibration.unwrap();
        assert!(cal.is_calculable());
        assert_eq!(cal.calibration_points[0].click, 10.0);
        assert_eq!(cal.micron_for_click_rounded(0.0), Some(0));
        assert_eq!(cal.micron_for_click_rounded(5.0), Some(150));
        assert_eq!(cal.micron_for_click_rounded(15.0), Some(450));
        assert_eq!(cal.micron_for_click_rounded(30.0), Some(900));
        assert_eq!(cal.micron_for_click_rounded(50.0), Some(1500));
        assert_eq!(cal.micron_for_click_rounded(60.0), Some(1800));
        assert_eq!(cal.micron_range(), Some((0, 1800)));

        // Non-uniform slopes: s1 = 30 um/click, s2 = 40 um/click
        let non_uniform = GrinderClickCalibration {
            max_clicks: Some(50.0),
            calibration_points: vec![
                GrinderCalibrationPoint {
                    click: 10.0,
                    micron: 200,
                },
                GrinderCalibrationPoint {
                    click: 20.0,
                    micron: 500,
                },
                GrinderCalibrationPoint {
                    click: 40.0,
                    micron: 1300,
                },
            ],
        };
        assert_eq!(non_uniform.slopes_micron_per_click(), Some((30.0, 40.0)));
        assert_eq!(non_uniform.micron_for_click_rounded(15.0), Some(350));
        assert_eq!(non_uniform.micron_for_click_rounded(30.0), Some(900));
        assert_eq!(non_uniform.micron_for_click_rounded(50.0), Some(1700));
        assert!(non_uniform.micron_for_click(51.0).is_none());

        let m = non_uniform.click_for_micron(900.0).unwrap();
        assert!((m.exact_click - 30.0).abs() < 1e-6);
        assert_eq!(m.nearest_click, 30.0);
        assert_eq!(m.nearest_click_micron, 900);
        assert!(!m.clamped);

        let clamped_hi = non_uniform.click_for_micron(2500.0).unwrap();
        assert!(clamped_hi.clamped);
        assert_eq!(clamped_hi.nearest_click, 50.0);

        let in_range_zero = non_uniform.click_for_micron(0.0).unwrap();
        assert!(!in_range_zero.clamped);
        assert!((in_range_zero.exact_click - (10.0 - 200.0 / 30.0)).abs() < 1e-6);
        assert_eq!(in_range_zero.nearest_click, 3.3);

        let steeper_lo = GrinderClickCalibration {
            max_clicks: Some(50.0),
            calibration_points: vec![
                GrinderCalibrationPoint {
                    click: 5.0,
                    micron: 250,
                },
                GrinderCalibrationPoint {
                    click: 15.0,
                    micron: 550,
                },
                GrinderCalibrationPoint {
                    click: 35.0,
                    micron: 1350,
                },
            ],
        };
        let clamped_lo = steeper_lo.click_for_micron(0.0).unwrap();
        assert!(clamped_lo.clamped);
        assert_eq!(clamped_lo.nearest_click, 0.0);

        // Invalid calibrations are rejected
        assert!(
            GrinderClickCalibration {
                max_clicks: Some(0.0),
                calibration_points: vec![],
            }
            .validate()
            .is_err()
        );
        assert!(
            GrinderClickCalibration {
                max_clicks: Some(60.0),
                calibration_points: vec![
                    GrinderCalibrationPoint {
                        click: 10.0,
                        micron: 300
                    },
                    GrinderCalibrationPoint {
                        click: 20.0,
                        micron: 600
                    },
                ],
            }
            .validate()
            .is_err()
        );
        assert!(
            GrinderClickCalibration {
                max_clicks: Some(60.0),
                calibration_points: vec![
                    GrinderCalibrationPoint {
                        click: 10.0,
                        micron: 300
                    },
                    GrinderCalibrationPoint {
                        click: 10.0,
                        micron: 600
                    },
                    GrinderCalibrationPoint {
                        click: 30.0,
                        micron: 900
                    },
                ],
            }
            .validate()
            .is_err()
        );
        assert!(
            GrinderClickCalibration {
                max_clicks: Some(30.0),
                calibration_points: vec![
                    GrinderCalibrationPoint {
                        click: 10.0,
                        micron: 300
                    },
                    GrinderCalibrationPoint {
                        click: 20.0,
                        micron: 600
                    },
                    GrinderCalibrationPoint {
                        click: 35.0,
                        micron: 900
                    },
                ],
            }
            .validate()
            .is_err()
        );
        assert!(
            GrinderClickCalibration {
                max_clicks: Some(60.0),
                calibration_points: vec![
                    GrinderCalibrationPoint {
                        click: 10.0,
                        micron: 500
                    },
                    GrinderCalibrationPoint {
                        click: 20.0,
                        micron: 500
                    },
                    GrinderCalibrationPoint {
                        click: 30.0,
                        micron: 900
                    },
                ],
            }
            .validate()
            .is_err()
        );
    }

    #[test]
    fn recipe_and_bean_field_config_category_resets_and_backward_compat() {
        let legacy: UserPreferences =
            serde_json::from_str(r#"{"bean_fields":{"crop_country":false}}"#).unwrap();
        assert!(!legacy.bean_fields.crop_country);
        assert!(legacy.recipe_fields.equip_grinder);

        let mut bf = BeanFieldConfig {
            crop_country: false,
            roast_date: false,
            quality_size_grade: false,
            ..BeanFieldConfig::default()
        };
        bf.reset_crop_info();
        assert!(bf.crop_country);
        assert!(!bf.roast_date);
        assert!(!bf.quality_size_grade);

        let mut rf = RecipeFieldConfig {
            equip_grinder: false,
            param_water_temp: false,
            pour_flow_rate: false,
            ..RecipeFieldConfig::default()
        };
        rf.reset_equipment();
        assert!(rf.equip_grinder);
        assert!(!rf.param_water_temp);
        assert!(!rf.pour_flow_rate);
        rf.reset_parameters();
        assert!(rf.param_water_temp);
        assert!(!rf.pour_flow_rate);
        rf.reset_pours();
        assert!(rf.pour_flow_rate);
    }

    #[test]
    fn ai_thinking_level_and_attachment_validation() {
        for lvl in AiThinkingLevel::all() {
            let parsed: AiThinkingLevel = lvl.as_str().parse().unwrap();
            assert_eq!(parsed, lvl);
            let json = serde_json::to_string(&lvl).unwrap();
            let round: AiThinkingLevel = serde_json::from_str(&json).unwrap();
            assert_eq!(round, lvl);
        }
        assert!("extreme".parse::<AiThinkingLevel>().is_err());

        // Legacy AiChatMessage without attachments deserializes cleanly
        let legacy_msg: AiChatMessage =
            serde_json::from_str(r#"{"role":"user","content":"hello"}"#).unwrap();
        assert!(legacy_msg.attachments.is_empty());

        let img = AiAttachment {
            name: "bean.png".to_string(),
            mime_type: "image/png".to_string(),
            text_content: None,
            data_url: Some("data:image/png;base64,iVBORw0KGgo=".to_string()),
            size_bytes: 8,
        };
        assert!(img.is_image());
        assert!(!img.is_pdf());
        assert_eq!(
            img.parse_data_url_base64(),
            Some(("image/png", "iVBORw0KGgo="))
        );
        assert!(img.validate().is_ok());

        let pdf = AiAttachment {
            name: "sheet.pdf".to_string(),
            mime_type: "application/pdf".to_string(),
            text_content: None,
            data_url: Some("data:application/pdf;base64,JVBERi0xLjQ=".to_string()),
            size_bytes: 8,
        };
        assert!(!pdf.is_image());
        assert!(pdf.is_pdf());
        assert!(pdf.validate().is_ok());

        let txt = AiAttachment {
            name: "notes.txt".to_string(),
            mime_type: "text/plain".to_string(),
            text_content: Some("V60 16g".to_string()),
            data_url: None,
            size_bytes: 7,
        };
        assert!(txt.validate().is_ok());

        let empty_att = AiAttachment {
            name: "empty.bin".to_string(),
            mime_type: "application/octet-stream".to_string(),
            text_content: None,
            data_url: None,
            size_bytes: 10,
        };
        assert!(empty_att.validate().is_err());

        let too_big = AiAttachment {
            name: "huge.png".to_string(),
            mime_type: "image/png".to_string(),
            text_content: None,
            data_url: Some("data:image/png;base64,AAAA".to_string()),
            size_bytes: MAX_AI_ATTACHMENT_BYTES + 1,
        };
        assert!(too_big.validate().is_err());
    }

    #[test]
    fn cloud_backend_config_modes_and_legacy_json() {
        let parse = |json: &str| serde_json::from_str::<CloudBackendConfig>(json).unwrap();

        for mode in CloudConnectionMode::all() {
            assert_eq!(
                serde_json::to_string(&mode).unwrap(),
                format!("\"{}\"", mode.as_str())
            );
            for config in [
                CloudBackendConfig::GoogleDrive {
                    mode,
                    root: "r".to_string(),
                    api_key: "k".to_string(),
                },
                CloudBackendConfig::OneDrive {
                    mode,
                    root: "r".to_string(),
                    api_key: "k".to_string(),
                },
                CloudBackendConfig::Dropbox {
                    mode,
                    root: "r".to_string(),
                    api_key: "k".to_string(),
                },
            ] {
                assert_eq!(parse(&serde_json::to_string(&config).unwrap()), config);
            }
        }

        assert_eq!(
            parse(r#"{"provider":"one_drive","root":"/coffee","access_token":"tok"}"#),
            CloudBackendConfig::OneDrive {
                mode: CloudConnectionMode::ApiKey,
                root: "/coffee".to_string(),
                api_key: "tok".to_string(),
            }
        );
        assert_eq!(
            parse(r#"{"provider":"dropbox","root":"/","access_token":""}"#),
            CloudBackendConfig::Dropbox {
                mode: CloudConnectionMode::ApiKey,
                root: "/".to_string(),
                api_key: String::new(),
            }
        );
        assert_eq!(
            parse(r#"{"provider":"google_drive","mode":"synced_folder","root":"G:\\My Drive"}"#),
            CloudBackendConfig::GoogleDrive {
                mode: CloudConnectionMode::SyncedFolder,
                root: r"G:\My Drive".to_string(),
                api_key: String::new(),
            }
        );
    }

    fn additive(name: &str, timing: AdditiveTiming) -> RecipeAdditive {
        RecipeAdditive {
            name: name.to_string(),
            amount: 120.0,
            unit: "ml".to_string(),
            temp_c: None,
            timing,
            note: None,
        }
    }

    /// Converts a recipe into an equivalent request payload via JSON.
    fn recipe_request<T: serde::de::DeserializeOwned>(recipe: &Recipe) -> T {
        serde_json::from_value(serde_json::to_value(recipe).unwrap()).unwrap()
    }

    #[test]
    fn recipe_category_and_additive_timing_round_trip() {
        for c in RecipeCategory::all() {
            assert_eq!(c.to_string().parse(), Ok(c));
            assert_eq!(c.label_ko().parse(), Ok(c));
        }
        for t in AdditiveTiming::all() {
            assert_eq!(t.to_string().parse(), Ok(t));
            assert_eq!(t.label_ko().parse(), Ok(t));
        }
        assert!(matches!(
            "tea".parse::<RecipeCategory>(),
            Err(CoreError::InvalidRecipeCategory { .. })
        ));
        assert!(matches!(
            "later".parse::<AdditiveTiming>(),
            Err(CoreError::InvalidAdditiveTiming { .. })
        ));

        let parsed: RecipeAdditive = serde_json::from_str(r#"{"name":"꿀","amount":5}"#).unwrap();
        assert_eq!(parsed.unit, "g");
        assert_eq!(parsed.timing, AdditiveTiming::AfterBrew);
    }

    #[test]
    fn recipe_additives_normalize_format_and_promote_to_variation() {
        let now = sample_time();
        let mut req: CreateRecipeRequest = recipe_request(&sample_recipe(now));
        let plain = Recipe::from_create_request(req.clone(), now).unwrap();
        assert!(!plain.is_variation());
        assert_eq!(plain.additives_summary(), None);

        req.additives = vec![
            RecipeAdditive {
                unit: "  ".to_string(),
                note: Some("  ".to_string()),
                ..additive("  시럽 ", AdditiveTiming::BeforeBrew)
            },
            RecipeAdditive {
                temp_c: Some(60.0),
                note: Some(" 스팀 ".to_string()),
                ..additive("우유", AdditiveTiming::AfterBrew)
            },
        ];
        let recipe = Recipe::from_create_request(req, now).unwrap();
        assert_eq!(recipe.recipe_category, RecipeCategory::Variation);
        assert!(recipe.is_variation());
        assert_eq!(recipe.before_brew_additives(), [&recipe.additives[0]]);
        assert_eq!(recipe.after_brew_additives(), [&recipe.additives[1]]);
        assert_eq!(
            recipe.additives_summary().as_deref(),
            Some("시럽 120g, 우유 120ml (60°C · 스팀)")
        );
        let mut warm = recipe.additives[1].clone();
        warm.note = None;
        warm.amount = 0.25;
        assert_eq!(warm.formatted(), "우유 0.25ml (60°C)");

        // Updates promote too, and removing every additive allows going back to filter.
        let mut updated = plain.clone();
        let mut update: UpdateRecipeRequest = recipe_request(&plain);
        update.additives = recipe.additives.clone();
        updated.apply_update(update.clone(), now).unwrap();
        assert_eq!(updated.recipe_category, RecipeCategory::Variation);
        update.additives.clear();
        updated.apply_update(update, now).unwrap();
        assert!(!updated.is_variation());
    }

    #[test]
    fn recipe_additive_validation() {
        let now = sample_time();
        let base = additive("우유", AdditiveTiming::AfterBrew);
        assert_eq!(base.validate(), Ok(()));
        let create = |a: RecipeAdditive| {
            let mut req: CreateRecipeRequest = recipe_request(&sample_recipe(now));
            req.additives = vec![a];
            Recipe::from_create_request(req, now)
        };
        assert!(matches!(
            create(RecipeAdditive {
                name: " ".to_string(),
                ..base.clone()
            }),
            Err(CoreError::EmptyField {
                field: "additives.name"
            })
        ));
        for amount in [0.0, -1.0, f64::NAN, f64::INFINITY] {
            assert!(matches!(
                create(RecipeAdditive {
                    amount,
                    ..base.clone()
                }),
                Err(CoreError::NonPositiveValue {
                    field: "additives.amount",
                    ..
                })
            ));
        }
        for (temp, ok) in [(0.0, true), (100.0, true), (-0.1, false), (100.1, false)] {
            let result = create(RecipeAdditive {
                temp_c: Some(temp),
                ..base.clone()
            });
            assert_eq!(result.is_ok(), ok, "{temp}");
        }
    }

    fn timer_plan(is_switch: bool, pours: Vec<PourStep>) -> BrewTimerPlan {
        let now = sample_time();
        let mut req: CreateRecipeRequest = recipe_request(&sample_recipe(now));
        req.is_switch_dripper = is_switch;
        req.total_time_min_sec = None;
        req.pours = pours;
        Recipe::from_create_request(req, now)
            .unwrap()
            .build_timer_plan()
    }

    fn flow_pour(step_order: u8, water_g: f64, interval_sec: u32) -> PourStep {
        PourStep {
            flow_rate_g_per_sec: Some(5.0),
            ..simple_pour(step_order, water_g, interval_sec)
        }
    }

    /// Smallest distance between neighboring ticks that share a lane.
    fn min_same_lane_gap(layout: &TimerAxisLayout) -> f64 {
        let mut min = f64::INFINITY;
        for (i, a) in layout.ticks.iter().enumerate() {
            for b in &layout.ticks[i + 1..] {
                if a.lane == b.lane {
                    min = min.min(b.pct - a.pct);
                }
            }
        }
        min
    }

    #[test]
    fn axis_layout_three_pours_staggers_pour_ends() {
        let layout = timer_plan(
            false,
            vec![
                flow_pour(1, 45.0, 40),
                flow_pour(2, 60.0, 40),
                flow_pour(3, 60.0, 60),
            ],
        )
        .build_axis_layout(11.0);

        let actual: Vec<_> = layout
            .ticks
            .iter()
            .map(|t| {
                (
                    t.time_label.as_str(),
                    t.short_label.as_str(),
                    t.kind,
                    t.lane,
                )
            })
            .collect();
        assert_eq!(
            actual,
            [
                ("00:00", "시작", TimerTickKind::Start, 0),
                ("00:09", "1차 완료", TimerTickKind::PourEnd, 1),
                ("00:40", "2차 시작", TimerTickKind::StepStart, 0),
                ("00:52", "2차 완료", TimerTickKind::PourEnd, 1),
                ("01:20", "3차 시작", TimerTickKind::StepStart, 0),
                ("01:32", "3차 완료", TimerTickKind::PourEnd, 1),
                ("02:20", "목표", TimerTickKind::End, 0),
            ]
        );
        assert_eq!(layout.ticks[0].detail_label, "시작 00:00");
        assert_eq!(layout.ticks[1].detail_label, "1차 푸어 완료 00:09");
        assert_eq!(layout.ticks[6].detail_label, "목표 완료 02:20");
        assert_eq!(layout.ticks[6].pct, 100.0);
        assert_eq!(layout.lane_count, 2);
        assert!(min_same_lane_gap(&layout) >= 11.0);
        assert_eq!(layout.recommended_min_width_px, 0);
    }

    #[test]
    fn axis_layout_dense_pours_use_extra_lane_and_request_width() {
        let pours = (1..=6)
            .map(|i| flow_pour(i, 20.0, if i == 6 { 60 } else { 12 }))
            .collect();
        let layout = timer_plan(false, pours).build_axis_layout(11.0);
        assert_eq!(layout.ticks.len(), 13);
        assert_eq!(layout.lane_count, 3);
        // Some step starts no longer fit in their preferred lane.
        assert!(
            layout
                .ticks
                .iter()
                .any(|t| t.kind == TimerTickKind::StepStart && t.lane != 0)
        );
        let expected = (54.0 / (min_same_lane_gap(&layout) / 100.0)).ceil() as u32;
        assert!(expected > 320);
        assert_eq!(layout.recommended_min_width_px, expected.min(1200));
    }

    #[test]
    fn axis_layout_without_flow_rates_stays_on_one_lane() {
        let layout = timer_plan(
            false,
            vec![
                simple_pour(1, 60.0, 45),
                simple_pour(2, 60.0, 45),
                simple_pour(3, 60.0, 60),
            ],
        )
        .build_axis_layout(11.0);
        assert_eq!(
            layout.ticks.iter().map(|t| t.sec).collect::<Vec<_>>(),
            [0, 45, 90, 150]
        );
        assert!(layout.ticks.iter().all(|t| t.lane == 0));
        assert_eq!(layout.lane_count, 1);
        assert_eq!(layout.recommended_min_width_px, 0);
    }

    #[test]
    fn axis_layout_includes_and_merges_switch_transitions() {
        let layout = timer_plan(
            true,
            vec![
                // Pouring for the whole interval makes its end coincide with step 2.
                PourStep {
                    switch_state: Some(SwitchState::Open),
                    ..flow_pour(1, 200.0, 40)
                },
                PourStep {
                    switch_state: Some(SwitchState::Closed),
                    switch_open_after_sec: Some(50),
                    ..flow_pour(2, 50.0, 80)
                },
            ],
        )
        .build_axis_layout(11.0);
        let actual: Vec<_> = layout
            .ticks
            .iter()
            .map(|t| (t.sec, t.kind, t.short_label.as_str(), t.lane))
            .collect();
        assert_eq!(
            actual,
            [
                (0, TimerTickKind::Start, "시작", 0),
                (40, TimerTickKind::StepStart, "2차·닫힘", 0),
                (50, TimerTickKind::PourEnd, "2차 완료", 1),
                (90, TimerTickKind::SwitchTransition, "밸브 열림", 1),
                (120, TimerTickKind::End, "목표", 0),
            ]
        );
        assert_eq!(
            layout.ticks[1].detail_label,
            "2차 시작 00:40 · 스위치 닫힘 00:40 · 1차 푸어 완료 00:40"
        );
        assert_eq!(layout.ticks[3].detail_label, "스위치 열림 01:30");
    }
}
