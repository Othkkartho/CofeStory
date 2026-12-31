use cofestory_core::{
    BeanType, BrewStyle, CreateBeanRequest, CreateCuppingNoteRequest, CreateEquipmentRequest,
    CreateRecipeRequest, CuppingScores, DripperShape, EquipmentKind, FilterShape, GrindSpec,
    NoteFilter, PourMethod, PourStep, RoastLevel, SwitchState, WaterRecommendation,
    WaterRecommendationKind,
};
use serde_json::{Value, json};
use uuid::Uuid;

use crate::repository::StorageRepository;
use crate::sqlite::SqliteRepository;

/// Metadata definition for a shared CofeStory AI/MCP tool.
#[derive(Debug, Clone)]
pub struct ToolSpec {
    pub name: &'static str,
    pub description: &'static str,
    pub input_schema: Value,
}

/// Outcome returned after executing a CofeStory AI/MCP tool call.
#[derive(Debug, Clone)]
pub struct ToolExecutionOutcome {
    pub tool_name: String,
    pub summary: String,
    pub result_json: Value,
    pub mutated: bool,
    pub is_error: bool,
}

/// Shared tool catalog exposed to MCP (`tools/list`), Anthropic, Gemini, and OpenAI.
pub fn cofestory_tool_specs() -> Vec<ToolSpec> {
    vec![
        ToolSpec {
            name: "list_recipes",
            description: "List all saved pour-over brewing recipes (summary with id, name, dripper, style, coffee/water, description).",
            input_schema: json!({
                "type": "object",
                "properties": {
                    "query": { "type": "string", "description": "Optional search keyword (name, dripper, description)." }
                }
            }),
        },
        ToolSpec {
            name: "get_recipe",
            description: "Fetch full details of a single brewing recipe by UUID id or exact/partial name.",
            input_schema: json!({
                "type": "object",
                "properties": {
                    "id": { "type": "string", "description": "Recipe UUID." },
                    "name": { "type": "string", "description": "Recipe name lookup (used when id is omitted)." }
                }
            }),
        },
        ToolSpec {
            name: "create_recipe",
            description: "Create and save a new fixed pour-over recipe in CofeStory.",
            input_schema: json!({
                "type": "object",
                "required": ["name", "dripper", "ref_coffee_g", "pours"],
                "properties": {
                    "name": { "type": "string" },
                    "dripper": { "type": "string" },
                    "grinder": { "type": "string" },
                    "filter": { "type": "string" },
                    "brew_style": { "type": "string", "enum": ["hot", "iced"] },
                    "ice_g": { "type": "number" },
                    "is_switch_dripper": { "type": "boolean" },
                    "ref_coffee_g": { "type": "number" },
                    "water_temp_min_c": { "type": "number" },
                    "water_temp_max_c": { "type": "number" },
                    "description": { "type": "string", "description": "Short 1-line summary shown in list cards." },
                    "water_recommendation": {
                        "type": "object",
                        "properties": {
                            "kind": { "type": "string", "enum": ["ppm", "blend"] },
                            "value": { "type": "string" }
                        }
                    },
                    "memo": { "type": "string" },
                    "pours": {
                        "type": "array",
                        "items": {
                            "type": "object",
                            "required": ["water_g"],
                            "properties": {
                                "water_g": { "type": "number" },
                                "interval_sec": { "type": "integer", "description": "Seconds until next pour (or finish on last step)." },
                                "flow_rate_g_per_sec": { "type": "number", "description": "Recommended pour flow rate in g/s." },
                                "pour_method": { "type": "string", "enum": ["center", "circle"] },
                                "water_temp_c": { "type": "number" },
                                "agitate": { "type": "boolean" },
                                "agitation_note": { "type": "string" },
                                "switch_state": { "type": "string", "enum": ["open", "closed"] },
                                "switch_open_after_sec": { "type": "integer" }
                            }
                        }
                    }
                }
            }),
        },
        ToolSpec {
            name: "list_beans",
            description: "List saved coffee beans (optionally filtering by keyword or archived state).",
            input_schema: json!({
                "type": "object",
                "properties": {
                    "query": { "type": "string" },
                    "include_archived": { "type": "boolean" }
                }
            }),
        },
        ToolSpec {
            name: "create_bean",
            description: "Register a new coffee bean product in CofeStory with optional Crop Info, Roast Info, Bean Qualities, and Description.",
            input_schema: json!({
                "type": "object",
                "required": ["name"],
                "properties": {
                    "name": { "type": "string" },
                    "bean_type": { "type": "string", "enum": ["single", "blend"] },
                    "roastery": { "type": "string" },
                    "roast_date": { "type": "string", "description": "YYYY-MM-DD" },
                    "roast_level": { "type": "string", "enum": ["light", "medium_light", "medium", "medium_dark", "dark"] },
                    "flavor_notes": { "type": "string" },
                    "country": { "type": "string" },
                    "region": { "type": "string" },
                    "farm": { "type": "string" },
                    "producer": { "type": "string" },
                    "variety": { "type": "string" },
                    "process": { "type": "string" },
                    "altitude": { "type": "string" },
                    "crop_lot_id": { "type": "string" },
                    "crop_year": { "type": "string" },
                    "harvest_date": { "type": "string", "description": "YYYY-MM-DD" },
                    "roaster_type": { "type": "string" },
                    "roast_lot_id": { "type": "string" },
                    "roast_duration": { "type": "string" },
                    "recommended_degassing_date": { "type": "string", "description": "YYYY-MM-DD" },
                    "roast_color": { "type": "string" },
                    "moisture": { "type": "string" },
                    "bulk_density": { "type": "string" },
                    "true_density": { "type": "string" },
                    "avg_bean_diameter": { "type": "string" },
                    "screen_size": { "type": "string" },
                    "size_grade": { "type": "string" },
                    "memo": { "type": "string" }
                }
            }),
        },
        ToolSpec {
            name: "list_equipment",
            description: "List registered grinders, drippers, and paper filters.",
            input_schema: json!({
                "type": "object",
                "properties": {
                    "kind": { "type": "string", "enum": ["grinder", "dripper", "filter"] }
                }
            }),
        },
        ToolSpec {
            name: "create_equipment",
            description: "Register a new piece of coffee brewing equipment (grinder, dripper, or filter).",
            input_schema: json!({
                "type": "object",
                "required": ["kind", "name"],
                "properties": {
                    "kind": { "type": "string", "enum": ["grinder", "dripper", "filter"] },
                    "name": { "type": "string" },
                    "is_switch": { "type": "boolean" },
                    "dripper_shape": { "type": "string", "enum": ["cone", "flat_bottom", "hybrid"] },
                    "filter_shape": { "type": "string", "enum": ["cone", "flat_bottom"] },
                    "memo": { "type": "string" }
                }
            }),
        },
        ToolSpec {
            name: "list_brewing_notes",
            description: "List recent brewing/cupping notes (optionally filtered by search query).",
            input_schema: json!({
                "type": "object",
                "properties": {
                    "query": { "type": "string" },
                    "limit": { "type": "integer" }
                }
            }),
        },
        ToolSpec {
            name: "create_brewing_note",
            description: "Create a new brewing/cupping note linked to an existing recipe.",
            input_schema: json!({
                "type": "object",
                "required": ["recipe_id", "bean_name", "grinder_setting", "water_temp_c", "actual_coffee_g", "actual_water_g"],
                "properties": {
                    "recipe_id": { "type": "string" },
                    "bean_name": { "type": "string" },
                    "roastery": { "type": "string" },
                    "roast_level": { "type": "string", "enum": ["light", "medium_light", "medium", "medium_dark", "dark"] },
                    "grinder_setting": { "type": "string" },
                    "water_temp_c": { "type": "number" },
                    "total_time_sec": { "type": "integer" },
                    "actual_coffee_g": { "type": "number" },
                    "actual_water_g": { "type": "number" },
                    "actual_yield_g": { "type": "number" },
                    "tds_percent": { "type": "number" },
                    "overall_score": { "type": "number" },
                    "tasting_notes": { "type": "string" },
                    "cupping_memo": { "type": "string" }
                }
            }),
        },
    ]
}

fn opt_str(args: &Value, key: &str) -> Option<String> {
    args.get(key)
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(ToOwned::to_owned)
}

fn err_outcome(tool_name: &str, msg: impl Into<String>) -> ToolExecutionOutcome {
    let summary = msg.into();
    ToolExecutionOutcome {
        tool_name: tool_name.to_string(),
        result_json: json!({ "error": summary }),
        summary,
        mutated: false,
        is_error: true,
    }
}

/// Executes a named CofeStory tool against the provided [`SqliteRepository`].
pub async fn execute_cofestory_tool(
    repo: &SqliteRepository,
    name: &str,
    args: &Value,
) -> ToolExecutionOutcome {
    match name {
        "list_recipes" => {
            let query = opt_str(args, "query").map(|q| q.to_lowercase());
            match repo.list_recipes().await {
                Ok(list) => {
                    let filtered: Vec<Value> = list
                        .into_iter()
                        .filter(|r| match &query {
                            None => true,
                            Some(q) => {
                                r.name.to_lowercase().contains(q)
                                    || r.dripper.to_lowercase().contains(q)
                                    || r.description
                                        .as_deref()
                                        .unwrap_or("")
                                        .to_lowercase()
                                        .contains(q)
                            }
                        })
                        .map(|r| {
                            json!({
                                "id": r.id,
                                "name": r.name,
                                "dripper": r.dripper,
                                "description": r.description,
                                "brew_style": r.brew_style,
                                "ref_coffee_g": r.ref_coffee_g,
                                "ref_total_water_g": r.ref_total_water_g(),
                                "ratio": r.ref_ratio_formatted(),
                                "water_recommendation": r.water_recommendation.as_ref().map(|w| w.formatted()),
                                "is_switch_dripper": r.is_switch_dripper,
                            })
                        })
                        .collect();
                    let count = filtered.len();
                    ToolExecutionOutcome {
                        tool_name: name.to_string(),
                        summary: format!("레시피 {count}건 조회"),
                        result_json: json!({ "recipes": filtered, "count": count }),
                        mutated: false,
                        is_error: false,
                    }
                }
                Err(e) => err_outcome(name, e.to_string()),
            }
        }
        "get_recipe" => {
            let id_opt = opt_str(args, "id");
            let name_opt = opt_str(args, "name");
            let recipe_res = if let Some(id_raw) = id_opt {
                match Uuid::parse_str(&id_raw) {
                    Ok(id) => repo.get_recipe(id).await.map_err(|e| e.to_string()),
                    Err(_) => Err(format!("Invalid UUID: {id_raw}")),
                }
            } else if let Some(target_name) = name_opt {
                let needle = target_name.to_lowercase();
                repo.list_recipes()
                    .await
                    .map_err(|e| e.to_string())
                    .and_then(|list| {
                        list.into_iter()
                            .find(|r| r.name.to_lowercase() == needle)
                            .ok_or_else(|| format!("Recipe not found: {target_name}"))
                    })
            } else {
                Err("Either 'id' or 'name' must be provided.".to_string())
            };
            match recipe_res {
                Ok(r) => ToolExecutionOutcome {
                    tool_name: name.to_string(),
                    summary: format!("레시피 '{}' 상세 조회", r.name),
                    result_json: serde_json::to_value(&r).unwrap_or(json!({})),
                    mutated: false,
                    is_error: false,
                },
                Err(e) => err_outcome(name, e),
            }
        }
        "create_recipe" => {
            let Some(recipe_name) = opt_str(args, "name") else {
                return err_outcome(name, "Missing required field: name");
            };
            let Some(dripper) = opt_str(args, "dripper") else {
                return err_outcome(name, "Missing required field: dripper");
            };
            let Some(ref_coffee_g) = args.get("ref_coffee_g").and_then(Value::as_f64) else {
                return err_outcome(name, "Missing required numeric field: ref_coffee_g");
            };
            let Some(pours_arr) = args.get("pours").and_then(Value::as_array) else {
                return err_outcome(name, "Missing required array field: pours");
            };
            if pours_arr.is_empty() {
                return err_outcome(name, "At least one pour step is required.");
            }
            let mut pours = Vec::with_capacity(pours_arr.len());
            for (idx, p) in pours_arr.iter().enumerate() {
                let Some(water_g) = p.get("water_g").and_then(Value::as_f64) else {
                    return err_outcome(name, format!("Pour {} missing numeric water_g", idx + 1));
                };
                let interval_sec = p
                    .get("interval_sec")
                    .and_then(Value::as_u64)
                    .and_then(|v| u32::try_from(v).ok())
                    .unwrap_or(0);
                let pour_method = match opt_str(p, "pour_method") {
                    Some(raw) => match raw.parse::<PourMethod>() {
                        Ok(m) => Some(m),
                        Err(e) => return err_outcome(name, e.to_string()),
                    },
                    None => None,
                };
                let switch_state = opt_str(p, "switch_state").and_then(|s| match s.as_str() {
                    "closed" => Some(SwitchState::Closed),
                    "open" => Some(SwitchState::Open),
                    _ => None,
                });
                let switch_open_after_sec = p
                    .get("switch_open_after_sec")
                    .and_then(Value::as_u64)
                    .and_then(|v| u32::try_from(v).ok());
                let step_order = match u8::try_from(idx + 1) {
                    Ok(o) => o,
                    Err(_) => return err_outcome(name, "Too many pour steps (max 255)."),
                };
                pours.push(PourStep {
                    step_order,
                    water_g,
                    interval_sec,
                    agitate: p.get("agitate").and_then(Value::as_bool).unwrap_or(false),
                    agitation_note: opt_str(p, "agitation_note"),
                    switch_state,
                    switch_open_after_sec,
                    water_temp_c: p.get("water_temp_c").and_then(Value::as_f64),
                    flow_rate_g_per_sec: p.get("flow_rate_g_per_sec").and_then(Value::as_f64),
                    pour_method,
                });
            }
            let brew_style = opt_str(args, "brew_style")
                .and_then(|s| s.parse::<BrewStyle>().ok())
                .unwrap_or(BrewStyle::Hot);
            let water_recommendation = args.get("water_recommendation").and_then(|wr| {
                let kind =
                    opt_str(wr, "kind").and_then(|k| k.parse::<WaterRecommendationKind>().ok())?;
                let value = opt_str(wr, "value")?;
                Some(WaterRecommendation { kind, value })
            });
            let req = CreateRecipeRequest {
                name: recipe_name,
                grinder: opt_str(args, "grinder"),
                dripper,
                filter: opt_str(args, "filter"),
                brew_style,
                ice_g: args.get("ice_g").and_then(Value::as_f64),
                is_switch_dripper: args
                    .get("is_switch_dripper")
                    .and_then(Value::as_bool)
                    .unwrap_or(false),
                grind: GrindSpec::default(),
                water_temp_min_c: args.get("water_temp_min_c").and_then(Value::as_f64),
                water_temp_max_c: args.get("water_temp_max_c").and_then(Value::as_f64),
                ref_coffee_g,
                ref_yield_g: None,
                ref_yield_max_g: None,
                total_time_min_sec: None,
                total_time_max_sec: None,
                pours,
                description: opt_str(args, "description"),
                water_recommendation,
                memo: opt_str(args, "memo"),
            };
            match repo.create_recipe(req).await {
                Ok(created) => ToolExecutionOutcome {
                    tool_name: name.to_string(),
                    summary: format!("레시피 '{}' 등록 완료", created.name),
                    result_json: serde_json::to_value(&created).unwrap_or(json!({})),
                    mutated: true,
                    is_error: false,
                },
                Err(e) => err_outcome(name, e.to_string()),
            }
        }
        "list_beans" => {
            let query = opt_str(args, "query").map(|q| q.to_lowercase());
            let include_archived = args
                .get("include_archived")
                .and_then(Value::as_bool)
                .unwrap_or(false);
            match repo.list_beans().await {
                Ok(list) => {
                    let filtered: Vec<Value> = list
                        .into_iter()
                        .filter(|b| include_archived || !b.is_archived)
                        .filter(|b| match &query {
                            None => true,
                            Some(q) => {
                                b.name.to_lowercase().contains(q)
                                    || b.roastery
                                        .as_deref()
                                        .unwrap_or("")
                                        .to_lowercase()
                                        .contains(q)
                                    || b.country
                                        .as_deref()
                                        .unwrap_or("")
                                        .to_lowercase()
                                        .contains(q)
                                    || b.flavor_notes
                                        .as_deref()
                                        .unwrap_or("")
                                        .to_lowercase()
                                        .contains(q)
                            }
                        })
                        .map(|b| {
                            json!({
                                "id": b.id,
                                "name": b.name,
                                "bean_type": b.bean_type,
                                "roastery": b.roastery,
                                "roast_date": b.roast_date,
                                "roast_level": b.roast_level,
                                "country": b.country,
                                "variety": b.variety,
                                "process": b.process,
                                "flavor_notes": b.flavor_notes,
                                "is_archived": b.is_archived,
                            })
                        })
                        .collect();
                    let count = filtered.len();
                    ToolExecutionOutcome {
                        tool_name: name.to_string(),
                        summary: format!("원두 {count}건 조회"),
                        result_json: json!({ "beans": filtered, "count": count }),
                        mutated: false,
                        is_error: false,
                    }
                }
                Err(e) => err_outcome(name, e.to_string()),
            }
        }
        "create_bean" => {
            let Some(bean_name) = opt_str(args, "name") else {
                return err_outcome(name, "Missing required field: name");
            };
            let bean_type = opt_str(args, "bean_type")
                .and_then(|s| s.parse::<BeanType>().ok())
                .unwrap_or(BeanType::Single);
            let roast_level =
                opt_str(args, "roast_level").and_then(|s| s.parse::<RoastLevel>().ok());
            let req = CreateBeanRequest {
                name: bean_name,
                bean_type,
                roastery: opt_str(args, "roastery"),
                roast_date: opt_str(args, "roast_date"),
                roast_level,
                flavor_notes: opt_str(args, "flavor_notes"),
                memo: opt_str(args, "memo"),
                recommended_degassing_date: opt_str(args, "recommended_degassing_date"),
                region: opt_str(args, "region"),
                farm: opt_str(args, "farm"),
                producer: opt_str(args, "producer"),
                altitude: opt_str(args, "altitude"),
                country: opt_str(args, "country"),
                variety: opt_str(args, "variety"),
                process: opt_str(args, "process"),
                crop_lot_id: opt_str(args, "crop_lot_id"),
                crop_year: opt_str(args, "crop_year"),
                harvest_date: opt_str(args, "harvest_date"),
                roaster_type: opt_str(args, "roaster_type"),
                roast_lot_id: opt_str(args, "roast_lot_id"),
                roast_duration: opt_str(args, "roast_duration"),
                roast_color: opt_str(args, "roast_color"),
                moisture: opt_str(args, "moisture"),
                bulk_density: opt_str(args, "bulk_density"),
                true_density: opt_str(args, "true_density"),
                avg_bean_diameter: opt_str(args, "avg_bean_diameter"),
                screen_size: opt_str(args, "screen_size"),
                size_grade: opt_str(args, "size_grade"),
                ..CreateBeanRequest::default()
            };
            match repo.create_bean(req).await {
                Ok(created) => ToolExecutionOutcome {
                    tool_name: name.to_string(),
                    summary: format!("원두 '{}' 등록 완료", created.name),
                    result_json: serde_json::to_value(&created).unwrap_or(json!({})),
                    mutated: true,
                    is_error: false,
                },
                Err(e) => err_outcome(name, e.to_string()),
            }
        }
        "list_equipment" => {
            let kind = opt_str(args, "kind").and_then(|s| s.parse::<EquipmentKind>().ok());
            match repo.list_equipment(kind).await {
                Ok(list) => {
                    let count = list.len();
                    ToolExecutionOutcome {
                        tool_name: name.to_string(),
                        summary: format!("기물 {count}건 조회"),
                        result_json: json!({ "equipment": list, "count": count }),
                        mutated: false,
                        is_error: false,
                    }
                }
                Err(e) => err_outcome(name, e.to_string()),
            }
        }
        "create_equipment" => {
            let Some(kind_raw) = opt_str(args, "kind") else {
                return err_outcome(name, "Missing required field: kind");
            };
            let kind = match kind_raw.parse::<EquipmentKind>() {
                Ok(k) => k,
                Err(e) => return err_outcome(name, e.to_string()),
            };
            let Some(eq_name) = opt_str(args, "name") else {
                return err_outcome(name, "Missing required field: name");
            };
            let req = CreateEquipmentRequest {
                kind,
                name: eq_name,
                is_switch: args
                    .get("is_switch")
                    .and_then(Value::as_bool)
                    .unwrap_or(false),
                dripper_shape: opt_str(args, "dripper_shape")
                    .and_then(|s| s.parse::<DripperShape>().ok()),
                filter_shape: opt_str(args, "filter_shape")
                    .and_then(|s| s.parse::<FilterShape>().ok()),
                memo: opt_str(args, "memo"),
            };
            match repo.create_equipment(req).await {
                Ok(created) => ToolExecutionOutcome {
                    tool_name: name.to_string(),
                    summary: format!(
                        "기물 '{}' ({}) 등록 완료",
                        created.name,
                        created.kind.label_ko()
                    ),
                    result_json: serde_json::to_value(&created).unwrap_or(json!({})),
                    mutated: true,
                    is_error: false,
                },
                Err(e) => err_outcome(name, e.to_string()),
            }
        }
        "list_brewing_notes" => {
            let limit = args
                .get("limit")
                .and_then(Value::as_u64)
                .map(|v| v.min(50) as usize)
                .unwrap_or(20);
            let filter = NoteFilter {
                q: opt_str(args, "query"),
                ..NoteFilter::default()
            };
            match repo.list_notes(&filter).await {
                Ok(mut list) => {
                    list.truncate(limit);
                    let count = list.len();
                    ToolExecutionOutcome {
                        tool_name: name.to_string(),
                        summary: format!("브루잉 노트 {count}건 조회"),
                        result_json: json!({ "notes": list, "count": count }),
                        mutated: false,
                        is_error: false,
                    }
                }
                Err(e) => err_outcome(name, e.to_string()),
            }
        }
        "create_brewing_note" => {
            let Some(recipe_id_raw) = opt_str(args, "recipe_id") else {
                return err_outcome(name, "Missing required field: recipe_id");
            };
            let Ok(recipe_id) = Uuid::parse_str(&recipe_id_raw) else {
                return err_outcome(name, format!("Invalid recipe_id UUID: {recipe_id_raw}"));
            };
            let Some(bean_name) = opt_str(args, "bean_name") else {
                return err_outcome(name, "Missing required field: bean_name");
            };
            let Some(grinder_setting) = opt_str(args, "grinder_setting") else {
                return err_outcome(name, "Missing required field: grinder_setting");
            };
            let Some(water_temp_c) = args.get("water_temp_c").and_then(Value::as_f64) else {
                return err_outcome(name, "Missing required field: water_temp_c");
            };
            let Some(actual_coffee_g) = args.get("actual_coffee_g").and_then(Value::as_f64) else {
                return err_outcome(name, "Missing required field: actual_coffee_g");
            };
            let Some(actual_water_g) = args.get("actual_water_g").and_then(Value::as_f64) else {
                return err_outcome(name, "Missing required field: actual_water_g");
            };
            let roast_level = opt_str(args, "roast_level")
                .and_then(|s| s.parse::<RoastLevel>().ok())
                .unwrap_or(RoastLevel::MediumLight);
            let overall_score = args
                .get("overall_score")
                .and_then(Value::as_f64)
                .unwrap_or(80.0);
            let req = CreateCuppingNoteRequest {
                recipe_id,
                brewed_at: None,
                consumed_date: None,
                bean_id: None,
                bean_name,
                roastery: opt_str(args, "roastery"),
                roast_date: None,
                roast_level,
                actual_grinder: None,
                actual_filter: None,
                grinder_setting,
                actual_micron: None,
                water_temp_c,
                total_time_sec: args
                    .get("total_time_sec")
                    .and_then(Value::as_u64)
                    .and_then(|v| u32::try_from(v).ok()),
                actual_coffee_g,
                actual_water_g,
                actual_yield_g: args.get("actual_yield_g").and_then(Value::as_f64),
                tds_percent: args.get("tds_percent").and_then(Value::as_f64),
                scores: CuppingScores {
                    overall_score,
                    ..CuppingScores::default()
                },
                tasting_notes: opt_str(args, "tasting_notes"),
                cupping_memo: opt_str(args, "cupping_memo"),
            };
            match repo.create_note(req).await {
                Ok(created) => ToolExecutionOutcome {
                    tool_name: name.to_string(),
                    summary: format!("브루잉 노트 '{}' 등록 완료", created.bean_name),
                    result_json: serde_json::to_value(&created).unwrap_or(json!({})),
                    mutated: true,
                    is_error: false,
                },
                Err(e) => err_outcome(name, e.to_string()),
            }
        }
        other => err_outcome(other, format!("Unknown tool: {other}")),
    }
}
