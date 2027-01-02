use cofestory_core::{
    AdditiveTiming, Bean, BeanType, BlendComponent, BrewStyle, CoeScores, CreateBeanRequest,
    CreateCuppingNoteRequest, CreateEquipmentRequest, CreateRecipeRequest, CuppingScores,
    DripperShape, EquipmentKind, FilterShape, GrindSpec, NoteFilter, PourMethod, PourStep, Recipe,
    RecipeAdditive, RecipeCategory, RoastLevel, ScoreSystem, SwitchState, UpdateBeanRequest,
    UpdateCuppingNoteRequest, UpdateEquipmentRequest, UpdateRecipeRequest, WaterRecommendation,
    WaterRecommendationKind, parse_archive_number_query,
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
    pub is_write: bool,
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

fn pour_step_schema() -> Value {
    json!({
        "type": "object",
        "required": ["water_g"],
        "properties": {
            "water_g": { "type": "number" },
            "interval_sec": { "type": "integer", "description": "Seconds until next pour (or finish wait on last step)." },
            "flow_rate_g_per_sec": { "type": "number", "description": "Recommended pour flow rate in g/s." },
            "pour_method": { "type": "string", "enum": ["center", "circle"] },
            "water_temp_c": { "type": "number" },
            "agitate": { "type": "boolean" },
            "agitation_note": { "type": "string" },
            "switch_state": { "type": "string", "enum": ["open", "closed"] },
            "switch_open_after_sec": { "type": "integer" }
        }
    })
}

fn additive_schema() -> Value {
    json!({
        "type": "object",
        "required": ["name", "amount"],
        "properties": {
            "name": { "type": "string", "description": "Ingredient name, e.g. milk, syrup, tonic water." },
            "amount": { "type": "number" },
            "unit": { "type": "string", "description": "Unit of amount such as g or ml (default g)." },
            "temp_c": { "type": "number" },
            "timing": { "type": "string", "enum": ["before_brew", "after_brew"], "description": "When to add it (default after_brew)." },
            "note": { "type": "string" }
        }
    })
}

fn bean_schema(is_update: bool) -> Value {
    let mut props = serde_json::Map::new();
    let str_type = if is_update {
        json!(["string", "null"])
    } else {
        json!("string")
    };
    let num_type = if is_update {
        json!(["number", "null"])
    } else {
        json!("number")
    };

    if is_update {
        props.insert(
            "id".into(),
            json!({ "type": "string", "description": "Bean UUID to update." }),
        );
    }
    props.insert("name".into(), json!({ "type": "string" }));
    props.insert(
        "bean_type".into(),
        json!({ "type": "string", "enum": ["single", "blend"] }),
    );
    props.insert(
        "blend_components".into(),
        json!({
            "type": "array",
            "items": {
                "type": "object",
                "required": ["origin_name", "percentage"],
                "properties": {
                    "origin_name": { "type": "string" },
                    "percentage": { "type": "number" }
                }
            }
        }),
    );
    props.insert(
        "roast_level".into(),
        if is_update {
            json!({ "type": ["string", "null"], "enum": ["light", "medium_light", "medium", "medium_dark", "dark", null] })
        } else {
            json!({ "type": "string", "enum": ["light", "medium_light", "medium", "medium_dark", "dark"] })
        },
    );
    props.insert("is_archived".into(), json!({ "type": "boolean" }));
    for field in [
        "roastery",
        "roast_date",
        "recommended_degassing_date",
        "flavor_notes",
        "memo",
        "country",
        "region",
        "farm",
        "washing_station",
        "producer",
        "variety",
        "process",
        "altitude",
        "crop_lot_id",
        "crop_year",
        "harvest_date",
        "roaster_type",
        "roast_lot_id",
        "roast_duration",
        "roast_color",
        "moisture",
        "bulk_density",
        "true_density",
        "avg_bean_diameter",
        "screen_size",
        "size_grade",
        "purchase_url",
    ] {
        props.insert(field.into(), json!({ "type": str_type.clone() }));
    }
    for field in ["acidity", "body", "fermentation"] {
        props.insert(field.into(), json!({ "type": num_type.clone() }));
    }

    let required = if is_update {
        json!(["id"])
    } else {
        json!(["name"])
    };
    json!({
        "type": "object",
        "required": required,
        "properties": Value::Object(props)
    })
}

fn all_tool_specs() -> Vec<ToolSpec> {
    vec![
        // --- Read Tools (always enabled) ---
        ToolSpec {
            name: "list_recipes",
            description: "List saved pour-over brewing recipes (summary with id, name, dripper, style, coffee/water, description).",
            is_write: false,
            input_schema: json!({
                "type": "object",
                "properties": {
                    "query": { "type": "string", "description": "Optional search keyword (name, dripper, description)." },
                    "brew_style": { "type": "string", "enum": ["hot", "iced"] },
                    "recipe_category": { "type": "string", "enum": ["filter", "variation"] }
                }
            }),
        },
        ToolSpec {
            name: "get_recipe",
            description: "Fetch full details of a single brewing recipe by UUID id or name, including derived totals, ratio, pour summary, and timer plan.",
            is_write: false,
            input_schema: json!({
                "type": "object",
                "properties": {
                    "id": { "type": "string", "description": "Recipe UUID." },
                    "name": { "type": "string", "description": "Recipe name lookup (used when id is omitted)." }
                }
            }),
        },
        ToolSpec {
            name: "list_beans",
            description: "List saved coffee beans (omits raw image bytes; includes has_image flag).",
            is_write: false,
            input_schema: json!({
                "type": "object",
                "properties": {
                    "query": { "type": "string", "description": "Optional keyword matching name, roastery, flavor_notes, or origin. '#N' or 'N' also matches the archive number." },
                    "archive_number": { "type": "integer", "description": "Filter by auto-assigned archive number (e.g. 1 for #1)." },
                    "include_archived": { "type": "boolean", "description": "Include finished/archived beans when true (default false)." }
                }
            }),
        },
        ToolSpec {
            name: "get_bean",
            description: "Fetch full details of a single coffee bean by UUID id, archive_number, or name (omits raw image bytes; includes has_image flag).",
            is_write: false,
            input_schema: json!({
                "type": "object",
                "properties": {
                    "id": { "type": "string", "description": "Bean UUID." },
                    "archive_number": { "type": "integer", "description": "Bean archive number (e.g. 1 for #1)." },
                    "name": { "type": "string", "description": "Bean name lookup, also accepting '#1' or '#1 - Name' (used when id and archive_number are omitted)." }
                }
            }),
        },
        ToolSpec {
            name: "list_equipment",
            description: "List registered grinders, drippers, and paper filters.",
            is_write: false,
            input_schema: json!({
                "type": "object",
                "properties": {
                    "kind": { "type": "string", "enum": ["grinder", "dripper", "filter"] }
                }
            }),
        },
        ToolSpec {
            name: "list_brewing_notes",
            description: "List saved brewing/cupping notes with optional search and filter criteria.",
            is_write: false,
            input_schema: json!({
                "type": "object",
                "properties": {
                    "query": { "type": "string", "description": "Keyword matching bean name, roastery, tasting notes, or memo." },
                    "recipe_id": { "type": "string", "description": "Filter by recipe UUID." },
                    "roast_level": { "type": "string", "enum": ["light", "medium_light", "medium", "medium_dark", "dark"] },
                    "limit": { "type": "integer", "description": "Maximum number of notes to return (default 25)." }
                }
            }),
        },
        ToolSpec {
            name: "get_brewing_note",
            description: "Fetch full details of a single brewing/cupping note by UUID id.",
            is_write: false,
            input_schema: json!({
                "type": "object",
                "required": ["id"],
                "properties": {
                    "id": { "type": "string", "description": "Brewing note UUID." }
                }
            }),
        },
        ToolSpec {
            name: "list_roasteries",
            description: "List registered coffee roasteries.",
            is_write: false,
            input_schema: json!({
                "type": "object",
                "properties": {}
            }),
        },
        // --- Write Tools (Create + Update only; NO delete tools) ---
        ToolSpec {
            name: "create_recipe",
            description: "Create and save a new fixed pour-over recipe in CofeStory.",
            is_write: true,
            input_schema: json!({
                "type": "object",
                "required": ["name", "dripper", "ref_coffee_g", "pours"],
                "properties": {
                    "name": { "type": "string" },
                    "dripper": { "type": "string" },
                    "grinder": { "type": "string" },
                    "filter": { "type": "string" },
                    "brew_style": { "type": "string", "enum": ["hot", "iced"] },
                    "recipe_category": { "type": "string", "enum": ["filter", "variation"], "description": "Becomes variation automatically when additives are given." },
                    "additives": { "type": "array", "items": additive_schema() },
                    "ice_g": { "type": "number" },
                    "is_switch_dripper": { "type": "boolean" },
                    "grind_min_setting": { "type": "string" },
                    "grind_max_setting": { "type": "string" },
                    "grind_min_micron": { "type": "integer" },
                    "grind_max_micron": { "type": "integer" },
                    "ref_coffee_g": { "type": "number" },
                    "ref_yield_g": { "type": "number" },
                    "ref_yield_max_g": { "type": "number" },
                    "total_time_min_sec": { "type": "integer" },
                    "total_time_max_sec": { "type": "integer" },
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
                    "pours": { "type": "array", "items": pour_step_schema() }
                }
            }),
        },
        ToolSpec {
            name: "update_recipe",
            description: "Update an existing recipe by UUID id. Only provided fields are changed.",
            is_write: true,
            input_schema: json!({
                "type": "object",
                "required": ["id"],
                "properties": {
                    "id": { "type": "string", "description": "Recipe UUID to update." },
                    "name": { "type": "string" },
                    "dripper": { "type": "string" },
                    "grinder": { "type": ["string", "null"] },
                    "filter": { "type": ["string", "null"] },
                    "brew_style": { "type": "string", "enum": ["hot", "iced"] },
                    "recipe_category": { "type": "string", "enum": ["filter", "variation"], "description": "To change a variation back to filter, also pass an empty additives array." },
                    "additives": { "type": ["array", "null"], "items": additive_schema(), "description": "Replaces the whole additive list; an empty array removes all additives." },
                    "ice_g": { "type": ["number", "null"] },
                    "is_switch_dripper": { "type": "boolean" },
                    "grind_min_setting": { "type": ["string", "null"] },
                    "grind_max_setting": { "type": ["string", "null"] },
                    "grind_min_micron": { "type": ["integer", "null"] },
                    "grind_max_micron": { "type": ["integer", "null"] },
                    "ref_coffee_g": { "type": "number" },
                    "ref_yield_g": { "type": ["number", "null"] },
                    "ref_yield_max_g": { "type": ["number", "null"] },
                    "total_time_min_sec": { "type": ["integer", "null"] },
                    "total_time_max_sec": { "type": ["integer", "null"] },
                    "water_temp_min_c": { "type": ["number", "null"] },
                    "water_temp_max_c": { "type": ["number", "null"] },
                    "description": { "type": ["string", "null"] },
                    "water_recommendation": {
                        "type": ["object", "null"],
                        "properties": {
                            "kind": { "type": "string", "enum": ["ppm", "blend"] },
                            "value": { "type": "string" }
                        }
                    },
                    "memo": { "type": ["string", "null"] },
                    "pours": { "type": "array", "items": pour_step_schema() }
                }
            }),
        },
        ToolSpec {
            name: "create_bean",
            description: "Register a new coffee bean product with optional 4-category metadata.",
            is_write: true,
            input_schema: bean_schema(false),
        },
        ToolSpec {
            name: "update_bean",
            description: "Update an existing coffee bean by UUID id (preserves stored image). Only provided fields are changed.",
            is_write: true,
            input_schema: bean_schema(true),
        },
        ToolSpec {
            name: "create_equipment",
            description: "Register a new grinder, dripper, or paper filter.",
            is_write: true,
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
            name: "update_equipment",
            description: "Update an existing grinder, dripper, or filter by UUID id. Only provided fields are changed.",
            is_write: true,
            input_schema: json!({
                "type": "object",
                "required": ["id"],
                "properties": {
                    "id": { "type": "string", "description": "Equipment UUID to update." },
                    "kind": { "type": "string", "enum": ["grinder", "dripper", "filter"] },
                    "name": { "type": "string" },
                    "is_switch": { "type": "boolean" },
                    "dripper_shape": { "type": ["string", "null"], "enum": ["cone", "flat_bottom", "hybrid", null] },
                    "filter_shape": { "type": ["string", "null"], "enum": ["cone", "flat_bottom", null] },
                    "memo": { "type": ["string", "null"] }
                }
            }),
        },
        ToolSpec {
            name: "create_brewing_note",
            description: "Record a new brewing/cupping note linked to an existing recipe.",
            is_write: true,
            input_schema: json!({
                "type": "object",
                "required": ["bean_name", "grinder_setting", "water_temp_c", "actual_coffee_g", "actual_water_g"],
                "properties": {
                    "recipe_id": { "type": "string", "description": "Recipe UUID." },
                    "recipe_name": { "type": "string", "description": "Recipe name lookup (used when recipe_id is omitted)." },
                    "bean_id": { "type": "string" },
                    "bean_name": { "type": "string" },
                    "roastery": { "type": "string" },
                    "roast_date": { "type": "string", "description": "YYYY-MM-DD" },
                    "consumed_date": { "type": "string", "description": "YYYY-MM-DD" },
                    "roast_level": { "type": "string", "enum": ["light", "medium_light", "medium", "medium_dark", "dark"] },
                    "actual_grinder": { "type": "string" },
                    "actual_filter": { "type": "string" },
                    "grinder_setting": { "type": "string" },
                    "actual_micron": { "type": "integer" },
                    "water_temp_c": { "type": "number" },
                    "total_time_sec": { "type": "integer" },
                    "actual_coffee_g": { "type": "number" },
                    "actual_water_g": { "type": "number" },
                    "actual_yield_g": { "type": "number" },
                    "tds_percent": { "type": "number" },
                    "overall_score": { "type": "number" },
                    "aroma": { "type": "number" },
                    "acidity": { "type": "number" },
                    "sweetness": { "type": "number" },
                    "bitterness": { "type": "number" },
                    "body": { "type": "number" },
                    "score_system": { "type": "string", "enum": ["standard", "coe"] },
                    "tasting_notes": { "type": "string" },
                    "cupping_memo": { "type": "string" }
                }
            }),
        },
        ToolSpec {
            name: "update_brewing_note",
            description: "Update an existing brewing/cupping note by UUID id. Only provided fields are changed.",
            is_write: true,
            input_schema: json!({
                "type": "object",
                "required": ["id"],
                "properties": {
                    "id": { "type": "string", "description": "Brewing note UUID to update." },
                    "bean_name": { "type": "string" },
                    "roastery": { "type": ["string", "null"] },
                    "roast_date": { "type": ["string", "null"] },
                    "consumed_date": { "type": ["string", "null"] },
                    "roast_level": { "type": "string", "enum": ["light", "medium_light", "medium", "medium_dark", "dark"] },
                    "actual_grinder": { "type": ["string", "null"] },
                    "actual_filter": { "type": ["string", "null"] },
                    "grinder_setting": { "type": "string" },
                    "actual_micron": { "type": ["integer", "null"] },
                    "water_temp_c": { "type": "number" },
                    "total_time_sec": { "type": ["integer", "null"] },
                    "actual_coffee_g": { "type": "number" },
                    "actual_water_g": { "type": "number" },
                    "actual_yield_g": { "type": ["number", "null"] },
                    "tds_percent": { "type": ["number", "null"] },
                    "overall_score": { "type": "number" },
                    "aroma": { "type": "number" },
                    "acidity": { "type": "number" },
                    "sweetness": { "type": "number" },
                    "bitterness": { "type": "number" },
                    "body": { "type": "number" },
                    "score_system": { "type": "string", "enum": ["standard", "coe"] },
                    "tasting_notes": { "type": ["string", "null"] },
                    "cupping_memo": { "type": ["string", "null"] }
                }
            }),
        },
    ]
}

/// Shared tool catalog exposed to MCP (`tools/list`), Anthropic, Gemini, OpenAI, and Local LLMs.
///
/// When `read_only` is `true`, only read tools are advertised. Delete tools are never exposed.
pub fn cofestory_tool_specs(read_only: bool) -> Vec<ToolSpec> {
    all_tool_specs()
        .into_iter()
        .filter(|spec| !read_only || !spec.is_write)
        .collect()
}

pub fn is_write_tool(name: &str) -> bool {
    all_tool_specs()
        .into_iter()
        .any(|spec| spec.name == name && spec.is_write)
}

fn err_outcome(name: &str, message: impl Into<String>) -> ToolExecutionOutcome {
    let msg = message.into();
    ToolExecutionOutcome {
        tool_name: name.to_string(),
        summary: msg.clone(),
        result_json: json!({ "error": msg }),
        mutated: false,
        is_error: true,
    }
}

fn opt_str(args: &Value, key: &str) -> Option<String> {
    args.get(key)
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(ToOwned::to_owned)
}

fn patch_opt_str(args: &Value, key: &str, current: &Option<String>) -> Option<String> {
    match args.get(key) {
        None => current.clone(),
        Some(Value::Null) => None,
        Some(Value::String(s)) => {
            let t = s.trim();
            if t.is_empty() {
                None
            } else {
                Some(t.to_string())
            }
        }
        Some(_) => current.clone(),
    }
}

fn patch_opt_f64(args: &Value, key: &str, current: Option<f64>) -> Option<f64> {
    match args.get(key) {
        None => current,
        Some(Value::Null) => None,
        Some(v) => v.as_f64().or(current),
    }
}

fn patch_opt_u32(args: &Value, key: &str, current: Option<u32>) -> Option<u32> {
    match args.get(key) {
        None => current,
        Some(Value::Null) => None,
        Some(v) => v.as_u64().and_then(|n| u32::try_from(n).ok()).or(current),
    }
}

fn parse_water_rec(val: &Value) -> Option<WaterRecommendation> {
    let kind_str = val.get("kind").and_then(Value::as_str)?;
    let kind: WaterRecommendationKind = kind_str.parse().ok()?;
    let value = val.get("value").and_then(Value::as_str)?.trim().to_string();
    if value.is_empty() {
        return None;
    }
    Some(WaterRecommendation { kind, value })
}

fn parse_blend_components(val: &Value) -> Vec<BlendComponent> {
    val.as_array()
        .map(|arr| {
            arr.iter()
                .filter_map(|item| {
                    let origin_name = item
                        .get("origin_name")
                        .and_then(Value::as_str)?
                        .trim()
                        .to_string();
                    let percentage = item.get("percentage").and_then(Value::as_f64)?;
                    if origin_name.is_empty() {
                        return None;
                    }
                    Some(BlendComponent {
                        origin_name,
                        percentage,
                    })
                })
                .collect()
        })
        .unwrap_or_default()
}

fn parse_pours(arr: &[Value]) -> Result<Vec<PourStep>, String> {
    if arr.is_empty() {
        return Err("At least one pour step is required.".to_string());
    }
    let mut pours = Vec::with_capacity(arr.len());
    for (idx, p) in arr.iter().enumerate() {
        let water_g = p
            .get("water_g")
            .and_then(Value::as_f64)
            .ok_or_else(|| format!("pours[{idx}].water_g must be a number."))?;
        let interval_sec = p
            .get("interval_sec")
            .and_then(Value::as_u64)
            .and_then(|v| u32::try_from(v).ok())
            .unwrap_or(0);
        let switch_state = match p.get("switch_state").and_then(Value::as_str) {
            Some("open") => Some(SwitchState::Open),
            Some("closed") => Some(SwitchState::Closed),
            _ => None,
        };
        let pour_method = p
            .get("pour_method")
            .and_then(Value::as_str)
            .and_then(|s| s.parse::<PourMethod>().ok());
        pours.push(PourStep {
            step_order: u8::try_from(idx + 1).unwrap_or(u8::MAX),
            water_g,
            interval_sec,
            agitate: p.get("agitate").and_then(Value::as_bool).unwrap_or(false),
            agitation_note: opt_str(p, "agitation_note"),
            switch_state,
            switch_open_after_sec: p
                .get("switch_open_after_sec")
                .and_then(Value::as_u64)
                .and_then(|v| u32::try_from(v).ok()),
            water_temp_c: p.get("water_temp_c").and_then(Value::as_f64),
            flow_rate_g_per_sec: p.get("flow_rate_g_per_sec").and_then(Value::as_f64),
            pour_method,
        });
    }
    Ok(pours)
}

fn parse_additives(arr: &[Value]) -> Result<Vec<RecipeAdditive>, String> {
    arr.iter()
        .enumerate()
        .map(|(idx, a)| {
            let n = idx + 1;
            let name = opt_str(a, "name")
                .ok_or_else(|| format!("Additive #{n} is missing required string 'name'."))?;
            let amount = a
                .get("amount")
                .and_then(Value::as_f64)
                .ok_or_else(|| format!("Additive #{n} is missing required number 'amount'."))?;
            let timing = match opt_str(a, "timing") {
                Some(t) => t
                    .parse::<AdditiveTiming>()
                    .map_err(|e| format!("Additive #{n}: {e}"))?,
                None => AdditiveTiming::default(),
            };
            Ok(RecipeAdditive {
                name,
                amount,
                // A blank unit is normalized to grams by the domain model.
                unit: opt_str(a, "unit").unwrap_or_default(),
                temp_c: a.get("temp_c").and_then(Value::as_f64),
                timing,
                note: opt_str(a, "note"),
            })
        })
        .collect()
}

/// Reads the optional `additives` argument; `null` means an empty list.
fn arg_additives(args: &Value) -> Result<Option<Vec<RecipeAdditive>>, String> {
    match args.get("additives") {
        None => Ok(None),
        Some(Value::Null) => Ok(Some(Vec::new())),
        Some(Value::Array(arr)) => parse_additives(arr).map(Some),
        Some(_) => Err("Field 'additives' must be an array.".to_string()),
    }
}

fn arg_recipe_category(args: &Value) -> Result<Option<RecipeCategory>, String> {
    opt_str(args, "recipe_category")
        .map(|s| s.parse::<RecipeCategory>().map_err(|e| e.to_string()))
        .transpose()
}

fn recipe_detail_json(r: &Recipe) -> Value {
    let mut val = serde_json::to_value(r).unwrap_or_else(|_| json!({}));
    if let Some(obj) = val.as_object_mut() {
        obj.insert("ref_total_water_g".into(), json!(r.ref_total_water_g()));
        obj.insert("ref_ratio".into(), json!(r.ref_ratio_formatted()));
        obj.insert("pour_summary".into(), json!(r.pour_summary()));
        obj.insert("timer_plan".into(), json!(r.build_timer_plan()));
    }
    val
}

/// Reads the optional `archive_number` argument, tolerating numeric strings such as `"1"` or `"#1"`.
fn arg_archive_number(args: &Value) -> Result<Option<u64>, String> {
    let parsed = match args.get("archive_number") {
        None | Some(Value::Null) => return Ok(None),
        Some(Value::String(s)) if s.trim().is_empty() => return Ok(None),
        Some(Value::String(s)) => parse_archive_number_query(s),
        Some(v) => v.as_u64(),
    };
    parsed
        .map(Some)
        .ok_or_else(|| "Field 'archive_number' must be a positive integer.".to_string())
}

async fn shows_archive_number(repo: &SqliteRepository) -> bool {
    repo.load_user_preferences()
        .await
        .unwrap_or_default()
        .bean_archive_numbering
}

fn bean_summary_json(bean: &Bean, include_details: bool, show_archive_number: bool) -> Value {
    let display_name = bean.display_name(show_archive_number);
    let has_image = bean
        .image_data_url
        .as_deref()
        .is_some_and(|s| !s.trim().is_empty());
    if include_details {
        let mut val = serde_json::to_value(bean).unwrap_or_else(|_| json!({}));
        if let Some(obj) = val.as_object_mut() {
            obj.remove("image_data_url");
            obj.insert("has_image".into(), json!(has_image));
            obj.insert("display_name".into(), json!(display_name));
        }
        val
    } else {
        json!({
            "id": bean.id,
            "archive_number": bean.archive_number,
            "display_name": display_name,
            "name": bean.name,
            "bean_type": bean.bean_type,
            "roastery": bean.roastery,
            "roast_date": bean.roast_date,
            "roast_level": bean.roast_level,
            "flavor_notes": bean.flavor_notes,
            "country": bean.country,
            "variety": bean.variety,
            "process": bean.process,
            "is_archived": bean.is_archived,
            "has_image": has_image
        })
    }
}

/// Executes a single shared CofeStory AI/MCP tool call against `repo`.
///
/// Enforces read-only mode even if a client attempts to invoke a write tool directly.
pub async fn execute_cofestory_tool(
    repo: &SqliteRepository,
    read_only: bool,
    name: &str,
    args: &Value,
) -> ToolExecutionOutcome {
    if read_only && is_write_tool(name) {
        return err_outcome(
            name,
            "읽기 전용 모드가 활성화되어 생성·수정 작업을 실행할 수 없습니다. (Read-only mode is enabled)",
        );
    }

    match name {
        "list_recipes" => exec_list_recipes(repo, args).await,
        "get_recipe" => exec_get_recipe(repo, args).await,
        "list_beans" => exec_list_beans(repo, args).await,
        "get_bean" => exec_get_bean(repo, args).await,
        "list_equipment" => exec_list_equipment(repo, args).await,
        "list_brewing_notes" => exec_list_brewing_notes(repo, args).await,
        "get_brewing_note" => exec_get_brewing_note(repo, args).await,
        "list_roasteries" => exec_list_roasteries(repo).await,
        "create_recipe" => exec_create_recipe(repo, args).await,
        "update_recipe" => exec_update_recipe(repo, args).await,
        "create_bean" => exec_create_bean(repo, args).await,
        "update_bean" => exec_update_bean(repo, args).await,
        "create_equipment" => exec_create_equipment(repo, args).await,
        "update_equipment" => exec_update_equipment(repo, args).await,
        "create_brewing_note" => exec_create_brewing_note(repo, args).await,
        "update_brewing_note" => exec_update_brewing_note(repo, args).await,
        other if other.starts_with("delete_") => {
            err_outcome(other, "삭제 도구는 보안 정책상 제공되지 않습니다.")
        }
        other => err_outcome(other, format!("Unknown tool: {other}")),
    }
}

async fn exec_list_recipes(repo: &SqliteRepository, args: &Value) -> ToolExecutionOutcome {
    let query = opt_str(args, "query").map(|s| s.to_lowercase());
    let style_filter = opt_str(args, "brew_style").and_then(|s| s.parse::<BrewStyle>().ok());
    let category_filter = match arg_recipe_category(args) {
        Ok(c) => c,
        Err(e) => return err_outcome("list_recipes", e),
    };
    match repo.list_recipes().await {
        Ok(list) => {
            let items: Vec<Value> = list
                .into_iter()
                .filter(|r| style_filter.is_none_or(|st| r.brew_style == st))
                .filter(|r| category_filter.is_none_or(|c| r.recipe_category == c))
                .filter(|r| {
                    query.as_ref().is_none_or(|q| {
                        r.name.to_lowercase().contains(q)
                            || r.dripper.to_lowercase().contains(q)
                            || r.description
                                .as_deref()
                                .is_some_and(|d| d.to_lowercase().contains(q))
                    })
                })
                .map(|r| {
                    json!({
                        "id": r.id,
                        "name": r.name,
                        "dripper": r.dripper,
                        "brew_style": r.brew_style,
                        "recipe_category": r.recipe_category,
                        "additives": r.additives,
                        "ref_coffee_g": r.ref_coffee_g,
                        "ref_total_water_g": r.ref_total_water_g(),
                        "ref_ratio": r.ref_ratio_formatted(),
                        "description": r.description,
                        "pour_count": r.pours.len()
                    })
                })
                .collect();
            ToolExecutionOutcome {
                tool_name: "list_recipes".into(),
                summary: format!("레시피 {}건 조회", items.len()),
                result_json: json!({ "recipes": items }),
                mutated: false,
                is_error: false,
            }
        }
        Err(e) => err_outcome("list_recipes", e.to_string()),
    }
}

async fn exec_get_recipe(repo: &SqliteRepository, args: &Value) -> ToolExecutionOutcome {
    if let Some(id_str) = opt_str(args, "id") {
        let Ok(id) = Uuid::parse_str(&id_str) else {
            return err_outcome("get_recipe", format!("Invalid UUID: {id_str}"));
        };
        return match repo.get_recipe(id).await {
            Ok(r) => ToolExecutionOutcome {
                tool_name: "get_recipe".into(),
                summary: format!("레시피 '{}' 상세 조회", r.name),
                result_json: recipe_detail_json(&r),
                mutated: false,
                is_error: false,
            },
            Err(e) => err_outcome("get_recipe", e.to_string()),
        };
    }
    let Some(name_q) = opt_str(args, "name").map(|s| s.to_lowercase()) else {
        return err_outcome("get_recipe", "Provide either 'id' or 'name'.");
    };
    match repo.list_recipes().await {
        Ok(list) => match list
            .into_iter()
            .find(|r| r.name.to_lowercase().contains(&name_q))
        {
            Some(r) => ToolExecutionOutcome {
                tool_name: "get_recipe".into(),
                summary: format!("레시피 '{}' 상세 조회", r.name),
                result_json: recipe_detail_json(&r),
                mutated: false,
                is_error: false,
            },
            None => err_outcome("get_recipe", format!("Recipe not found for '{name_q}'")),
        },
        Err(e) => err_outcome("get_recipe", e.to_string()),
    }
}

async fn exec_list_beans(repo: &SqliteRepository, args: &Value) -> ToolExecutionOutcome {
    let query = opt_str(args, "query").map(|s| s.to_lowercase());
    let query_number = query.as_deref().and_then(parse_archive_number_query);
    let archive_number = match arg_archive_number(args) {
        Ok(n) => n,
        Err(msg) => return err_outcome("list_beans", msg),
    };
    let show_number = shows_archive_number(repo).await;
    let include_archived = args
        .get("include_archived")
        .and_then(Value::as_bool)
        .unwrap_or(false);
    match repo.list_beans().await {
        Ok(list) => {
            let items: Vec<Value> = list
                .into_iter()
                .filter(|b| include_archived || !b.is_archived)
                .filter(|b| archive_number.is_none() || b.archive_number == archive_number)
                .filter(|b| {
                    query.as_ref().is_none_or(|q| {
                        b.name.to_lowercase().contains(q)
                            || (query_number.is_some() && b.archive_number == query_number)
                            || b.roastery
                                .as_deref()
                                .is_some_and(|s| s.to_lowercase().contains(q))
                            || b.flavor_notes
                                .as_deref()
                                .is_some_and(|s| s.to_lowercase().contains(q))
                            || b.country
                                .as_deref()
                                .is_some_and(|s| s.to_lowercase().contains(q))
                    })
                })
                .map(|b| bean_summary_json(&b, false, show_number))
                .collect();
            ToolExecutionOutcome {
                tool_name: "list_beans".into(),
                summary: format!("원두 {}건 조회", items.len()),
                result_json: json!({ "beans": items }),
                mutated: false,
                is_error: false,
            }
        }
        Err(e) => err_outcome("list_beans", e.to_string()),
    }
}

async fn exec_get_bean(repo: &SqliteRepository, args: &Value) -> ToolExecutionOutcome {
    match find_bean(repo, args).await {
        Ok(b) => ToolExecutionOutcome {
            tool_name: "get_bean".into(),
            summary: format!("원두 '{}' 상세 조회", b.name),
            result_json: bean_summary_json(&b, true, shows_archive_number(repo).await),
            mutated: false,
            is_error: false,
        },
        Err(msg) => err_outcome("get_bean", msg),
    }
}

/// Resolves a bean by `id`, then `archive_number`, then `name` (where a `#N` prefix wins over
/// substring matching).
async fn find_bean(repo: &SqliteRepository, args: &Value) -> Result<Bean, String> {
    if let Some(id_str) = opt_str(args, "id") {
        let id = Uuid::parse_str(&id_str).map_err(|_| format!("Invalid UUID: {id_str}"))?;
        return repo.get_bean(id).await.map_err(|e| e.to_string());
    }
    let archive_number = arg_archive_number(args)?;
    let name = opt_str(args, "name");
    if archive_number.is_none() && name.is_none() {
        return Err("Provide one of 'id', 'archive_number', or 'name'.".to_string());
    }

    let beans = repo.list_beans().await.map_err(|e| e.to_string())?;
    if let Some(num) = archive_number {
        return beans
            .into_iter()
            .find(|b| b.archive_number == Some(num))
            .ok_or_else(|| format!("Bean not found for archive number #{num}"));
    }

    let name = name.unwrap_or_default();
    let name_number = name
        .starts_with('#')
        .then(|| parse_archive_number_query(&name))
        .flatten();
    let name_q = name.to_lowercase();
    let pos = name_number
        .and_then(|num| beans.iter().position(|b| b.archive_number == Some(num)))
        .or_else(|| {
            beans
                .iter()
                .position(|b| b.name.to_lowercase().contains(&name_q))
        });
    pos.and_then(|idx| beans.into_iter().nth(idx))
        .ok_or_else(|| format!("Bean not found for '{name}'"))
}

async fn exec_list_equipment(repo: &SqliteRepository, args: &Value) -> ToolExecutionOutcome {
    let kind = opt_str(args, "kind").and_then(|s| s.parse::<EquipmentKind>().ok());
    match repo.list_equipment(kind).await {
        Ok(items) => ToolExecutionOutcome {
            tool_name: "list_equipment".into(),
            summary: format!("기물 {}건 조회", items.len()),
            result_json: json!({ "equipment": items }),
            mutated: false,
            is_error: false,
        },
        Err(e) => err_outcome("list_equipment", e.to_string()),
    }
}

async fn exec_list_brewing_notes(repo: &SqliteRepository, args: &Value) -> ToolExecutionOutcome {
    let recipe_id = match opt_str(args, "recipe_id") {
        Some(s) => match Uuid::parse_str(&s) {
            Ok(id) => Some(id),
            Err(_) => return err_outcome("list_brewing_notes", format!("Invalid recipe_id: {s}")),
        },
        None => None,
    };
    let roast_level = opt_str(args, "roast_level").and_then(|s| s.parse::<RoastLevel>().ok());
    let filter = NoteFilter {
        recipe_id,
        roast_level,
        q: opt_str(args, "query"),
        ..NoteFilter::default()
    };
    let limit = args
        .get("limit")
        .and_then(Value::as_u64)
        .map(|n| usize::try_from(n).unwrap_or(25).clamp(1, 100))
        .unwrap_or(25);
    match repo.list_notes(&filter).await {
        Ok(mut items) => {
            items.truncate(limit);
            ToolExecutionOutcome {
                tool_name: "list_brewing_notes".into(),
                summary: format!("브루잉 노트 {}건 조회", items.len()),
                result_json: json!({ "notes": items }),
                mutated: false,
                is_error: false,
            }
        }
        Err(e) => err_outcome("list_brewing_notes", e.to_string()),
    }
}

async fn exec_get_brewing_note(repo: &SqliteRepository, args: &Value) -> ToolExecutionOutcome {
    let Some(id_str) = opt_str(args, "id") else {
        return err_outcome("get_brewing_note", "Field 'id' is required.");
    };
    let Ok(id) = Uuid::parse_str(&id_str) else {
        return err_outcome("get_brewing_note", format!("Invalid UUID: {id_str}"));
    };
    match repo.get_note(id).await {
        Ok(note) => ToolExecutionOutcome {
            tool_name: "get_brewing_note".into(),
            summary: format!("브루잉 노트 '{}' 상세 조회", note.bean_name),
            result_json: serde_json::to_value(&note).unwrap_or_else(|_| json!({})),
            mutated: false,
            is_error: false,
        },
        Err(e) => err_outcome("get_brewing_note", e.to_string()),
    }
}

async fn exec_list_roasteries(repo: &SqliteRepository) -> ToolExecutionOutcome {
    match repo.list_roasteries().await {
        Ok(items) => ToolExecutionOutcome {
            tool_name: "list_roasteries".into(),
            summary: format!("로스터리 {}건 조회", items.len()),
            result_json: json!({ "roasteries": items }),
            mutated: false,
            is_error: false,
        },
        Err(e) => err_outcome("list_roasteries", e.to_string()),
    }
}

async fn exec_create_recipe(repo: &SqliteRepository, args: &Value) -> ToolExecutionOutcome {
    let Some(name) = opt_str(args, "name") else {
        return err_outcome("create_recipe", "Field 'name' is required.");
    };
    let Some(dripper) = opt_str(args, "dripper") else {
        return err_outcome("create_recipe", "Field 'dripper' is required.");
    };
    let Some(ref_coffee_g) = args.get("ref_coffee_g").and_then(Value::as_f64) else {
        return err_outcome("create_recipe", "Field 'ref_coffee_g' must be a number.");
    };
    let Some(pours_arr) = args.get("pours").and_then(Value::as_array) else {
        return err_outcome("create_recipe", "Field 'pours' must be a non-empty array.");
    };
    let pours = match parse_pours(pours_arr) {
        Ok(p) => p,
        Err(e) => return err_outcome("create_recipe", e),
    };
    let brew_style = opt_str(args, "brew_style")
        .and_then(|s| s.parse::<BrewStyle>().ok())
        .unwrap_or(BrewStyle::Hot);
    let water_recommendation = args.get("water_recommendation").and_then(parse_water_rec);

    let (category_arg, additives_arg) = match (arg_recipe_category(args), arg_additives(args)) {
        (Ok(c), Ok(a)) => (c, a),
        (Err(e), _) | (_, Err(e)) => return err_outcome("create_recipe", e),
    };

    let req = CreateRecipeRequest {
        name,
        grinder: opt_str(args, "grinder"),
        dripper,
        filter: opt_str(args, "filter"),
        brew_style,
        recipe_category: category_arg.unwrap_or_default(),
        additives: additives_arg.unwrap_or_default(),
        ice_g: args.get("ice_g").and_then(Value::as_f64),
        is_switch_dripper: args
            .get("is_switch_dripper")
            .and_then(Value::as_bool)
            .unwrap_or(false),
        grind: GrindSpec {
            min_setting: opt_str(args, "grind_min_setting"),
            max_setting: opt_str(args, "grind_max_setting"),
            min_micron: args
                .get("grind_min_micron")
                .and_then(Value::as_u64)
                .and_then(|n| u32::try_from(n).ok()),
            max_micron: args
                .get("grind_max_micron")
                .and_then(Value::as_u64)
                .and_then(|n| u32::try_from(n).ok()),
        },
        water_temp_min_c: args.get("water_temp_min_c").and_then(Value::as_f64),
        water_temp_max_c: args.get("water_temp_max_c").and_then(Value::as_f64),
        ref_coffee_g,
        ref_yield_g: args.get("ref_yield_g").and_then(Value::as_f64),
        ref_yield_max_g: args.get("ref_yield_max_g").and_then(Value::as_f64),
        total_time_min_sec: args
            .get("total_time_min_sec")
            .and_then(Value::as_u64)
            .and_then(|n| u32::try_from(n).ok()),
        total_time_max_sec: args
            .get("total_time_max_sec")
            .and_then(Value::as_u64)
            .and_then(|n| u32::try_from(n).ok()),
        pours,
        description: opt_str(args, "description"),
        water_recommendation,
        memo: opt_str(args, "memo"),
    };

    match repo.create_recipe(req).await {
        Ok(created) => ToolExecutionOutcome {
            tool_name: "create_recipe".into(),
            summary: format!("레시피 '{}' 생성됨", created.name),
            result_json: recipe_detail_json(&created),
            mutated: true,
            is_error: false,
        },
        Err(e) => err_outcome("create_recipe", e.to_string()),
    }
}

async fn exec_update_recipe(repo: &SqliteRepository, args: &Value) -> ToolExecutionOutcome {
    let Some(id_str) = opt_str(args, "id") else {
        return err_outcome("update_recipe", "Field 'id' is required.");
    };
    let Ok(id) = Uuid::parse_str(&id_str) else {
        return err_outcome("update_recipe", format!("Invalid UUID: {id_str}"));
    };
    let existing = match repo.get_recipe(id).await {
        Ok(r) => r,
        Err(e) => return err_outcome("update_recipe", e.to_string()),
    };

    let pours = match args.get("pours").and_then(Value::as_array) {
        Some(arr) => match parse_pours(arr) {
            Ok(p) => p,
            Err(e) => return err_outcome("update_recipe", e),
        },
        None => existing.pours.clone(),
    };

    let brew_style = opt_str(args, "brew_style")
        .and_then(|s| s.parse::<BrewStyle>().ok())
        .unwrap_or(existing.brew_style);

    let water_recommendation = match args.get("water_recommendation") {
        None => existing.water_recommendation.clone(),
        Some(Value::Null) => None,
        Some(v) => parse_water_rec(v).or_else(|| existing.water_recommendation.clone()),
    };

    let (category_arg, additives_arg) = match (arg_recipe_category(args), arg_additives(args)) {
        (Ok(c), Ok(a)) => (c, a),
        (Err(e), _) | (_, Err(e)) => return err_outcome("update_recipe", e),
    };

    let req = UpdateRecipeRequest {
        name: opt_str(args, "name").unwrap_or(existing.name),
        grinder: patch_opt_str(args, "grinder", &existing.grinder),
        dripper: opt_str(args, "dripper").unwrap_or(existing.dripper),
        filter: patch_opt_str(args, "filter", &existing.filter),
        brew_style,
        recipe_category: category_arg.unwrap_or(existing.recipe_category),
        additives: additives_arg.unwrap_or(existing.additives),
        ice_g: patch_opt_f64(args, "ice_g", existing.ice_g),
        is_switch_dripper: args
            .get("is_switch_dripper")
            .and_then(Value::as_bool)
            .unwrap_or(existing.is_switch_dripper),
        grind: GrindSpec {
            min_setting: patch_opt_str(args, "grind_min_setting", &existing.grind.min_setting),
            max_setting: patch_opt_str(args, "grind_max_setting", &existing.grind.max_setting),
            min_micron: patch_opt_u32(args, "grind_min_micron", existing.grind.min_micron),
            max_micron: patch_opt_u32(args, "grind_max_micron", existing.grind.max_micron),
        },
        water_temp_min_c: patch_opt_f64(args, "water_temp_min_c", existing.water_temp_min_c),
        water_temp_max_c: patch_opt_f64(args, "water_temp_max_c", existing.water_temp_max_c),
        ref_coffee_g: args
            .get("ref_coffee_g")
            .and_then(Value::as_f64)
            .unwrap_or(existing.ref_coffee_g),
        ref_yield_g: patch_opt_f64(args, "ref_yield_g", existing.ref_yield_g),
        ref_yield_max_g: patch_opt_f64(args, "ref_yield_max_g", existing.ref_yield_max_g),
        total_time_min_sec: patch_opt_u32(args, "total_time_min_sec", existing.total_time_min_sec),
        total_time_max_sec: patch_opt_u32(args, "total_time_max_sec", existing.total_time_max_sec),
        pours,
        description: patch_opt_str(args, "description", &existing.description),
        water_recommendation,
        memo: patch_opt_str(args, "memo", &existing.memo),
    };

    match repo.update_recipe(id, req).await {
        Ok(updated) => ToolExecutionOutcome {
            tool_name: "update_recipe".into(),
            summary: format!("레시피 '{}' 수정됨", updated.name),
            result_json: recipe_detail_json(&updated),
            mutated: true,
            is_error: false,
        },
        Err(e) => err_outcome("update_recipe", e.to_string()),
    }
}

async fn exec_create_bean(repo: &SqliteRepository, args: &Value) -> ToolExecutionOutcome {
    let Some(name) = opt_str(args, "name") else {
        return err_outcome("create_bean", "Field 'name' is required.");
    };
    let bean_type = opt_str(args, "bean_type")
        .and_then(|s| s.parse::<BeanType>().ok())
        .unwrap_or(BeanType::Single);
    let blend_components = args
        .get("blend_components")
        .map(parse_blend_components)
        .unwrap_or_default();
    let roast_level = opt_str(args, "roast_level").and_then(|s| s.parse::<RoastLevel>().ok());

    let req = CreateBeanRequest {
        name,
        bean_type,
        blend_components,
        roastery: opt_str(args, "roastery"),
        roast_date: opt_str(args, "roast_date"),
        roast_level,
        flavor_notes: opt_str(args, "flavor_notes"),
        memo: opt_str(args, "memo"),
        acidity: args.get("acidity").and_then(Value::as_f64),
        body: args.get("body").and_then(Value::as_f64),
        fermentation: args.get("fermentation").and_then(Value::as_f64),
        recommended_degassing_date: opt_str(args, "recommended_degassing_date"),
        is_archived: args
            .get("is_archived")
            .and_then(Value::as_bool)
            .unwrap_or(false),
        image_data_url: None,
        purchase_url: opt_str(args, "purchase_url"),
        region: opt_str(args, "region"),
        farm: opt_str(args, "farm"),
        washing_station: opt_str(args, "washing_station"),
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
    };

    match repo.create_bean(req).await {
        Ok(created) => ToolExecutionOutcome {
            tool_name: "create_bean".into(),
            summary: format!("원두 '{}' 등록됨", created.name),
            result_json: bean_summary_json(&created, true, shows_archive_number(repo).await),
            mutated: true,
            is_error: false,
        },
        Err(e) => err_outcome("create_bean", e.to_string()),
    }
}

async fn exec_update_bean(repo: &SqliteRepository, args: &Value) -> ToolExecutionOutcome {
    let Some(id_str) = opt_str(args, "id") else {
        return err_outcome("update_bean", "Field 'id' is required.");
    };
    let Ok(id) = Uuid::parse_str(&id_str) else {
        return err_outcome("update_bean", format!("Invalid UUID: {id_str}"));
    };
    let existing = match repo.get_bean(id).await {
        Ok(b) => b,
        Err(e) => return err_outcome("update_bean", e.to_string()),
    };

    let bean_type = opt_str(args, "bean_type")
        .and_then(|s| s.parse::<BeanType>().ok())
        .unwrap_or(existing.bean_type);
    let blend_components = match args.get("blend_components") {
        Some(v) => parse_blend_components(v),
        None => existing.blend_components.clone(),
    };
    let roast_level = match args.get("roast_level") {
        None => existing.roast_level,
        Some(Value::Null) => None,
        Some(Value::String(s)) => s.parse::<RoastLevel>().ok().or(existing.roast_level),
        Some(_) => existing.roast_level,
    };

    let req = UpdateBeanRequest {
        name: opt_str(args, "name").unwrap_or(existing.name),
        bean_type,
        blend_components,
        roastery: patch_opt_str(args, "roastery", &existing.roastery),
        roast_date: patch_opt_str(args, "roast_date", &existing.roast_date),
        roast_level,
        flavor_notes: patch_opt_str(args, "flavor_notes", &existing.flavor_notes),
        memo: patch_opt_str(args, "memo", &existing.memo),
        acidity: patch_opt_f64(args, "acidity", existing.acidity),
        body: patch_opt_f64(args, "body", existing.body),
        fermentation: patch_opt_f64(args, "fermentation", existing.fermentation),
        recommended_degassing_date: patch_opt_str(
            args,
            "recommended_degassing_date",
            &existing.recommended_degassing_date,
        ),
        is_archived: args
            .get("is_archived")
            .and_then(Value::as_bool)
            .unwrap_or(existing.is_archived),
        // Always preserve existing lossless image bytes on AI update.
        image_data_url: existing.image_data_url,
        purchase_url: patch_opt_str(args, "purchase_url", &existing.purchase_url),
        region: patch_opt_str(args, "region", &existing.region),
        farm: patch_opt_str(args, "farm", &existing.farm),
        washing_station: patch_opt_str(args, "washing_station", &existing.washing_station),
        producer: patch_opt_str(args, "producer", &existing.producer),
        altitude: patch_opt_str(args, "altitude", &existing.altitude),
        country: patch_opt_str(args, "country", &existing.country),
        variety: patch_opt_str(args, "variety", &existing.variety),
        process: patch_opt_str(args, "process", &existing.process),
        crop_lot_id: patch_opt_str(args, "crop_lot_id", &existing.crop_lot_id),
        crop_year: patch_opt_str(args, "crop_year", &existing.crop_year),
        harvest_date: patch_opt_str(args, "harvest_date", &existing.harvest_date),
        roaster_type: patch_opt_str(args, "roaster_type", &existing.roaster_type),
        roast_lot_id: patch_opt_str(args, "roast_lot_id", &existing.roast_lot_id),
        roast_duration: patch_opt_str(args, "roast_duration", &existing.roast_duration),
        roast_color: patch_opt_str(args, "roast_color", &existing.roast_color),
        moisture: patch_opt_str(args, "moisture", &existing.moisture),
        bulk_density: patch_opt_str(args, "bulk_density", &existing.bulk_density),
        true_density: patch_opt_str(args, "true_density", &existing.true_density),
        avg_bean_diameter: patch_opt_str(args, "avg_bean_diameter", &existing.avg_bean_diameter),
        screen_size: patch_opt_str(args, "screen_size", &existing.screen_size),
        size_grade: patch_opt_str(args, "size_grade", &existing.size_grade),
    };

    match repo.update_bean(id, req).await {
        Ok(updated) => ToolExecutionOutcome {
            tool_name: "update_bean".into(),
            summary: format!("원두 '{}' 수정됨", updated.name),
            result_json: bean_summary_json(&updated, true, shows_archive_number(repo).await),
            mutated: true,
            is_error: false,
        },
        Err(e) => err_outcome("update_bean", e.to_string()),
    }
}

async fn exec_create_equipment(repo: &SqliteRepository, args: &Value) -> ToolExecutionOutcome {
    let Some(kind_str) = opt_str(args, "kind") else {
        return err_outcome("create_equipment", "Field 'kind' is required.");
    };
    let Ok(kind) = kind_str.parse::<EquipmentKind>() else {
        return err_outcome("create_equipment", format!("Invalid kind: {kind_str}"));
    };
    let Some(name) = opt_str(args, "name") else {
        return err_outcome("create_equipment", "Field 'name' is required.");
    };
    let dripper_shape = opt_str(args, "dripper_shape").and_then(|s| s.parse::<DripperShape>().ok());
    let filter_shape = opt_str(args, "filter_shape").and_then(|s| s.parse::<FilterShape>().ok());

    let req = CreateEquipmentRequest {
        kind,
        name,
        is_switch: args
            .get("is_switch")
            .and_then(Value::as_bool)
            .unwrap_or(false),
        dripper_shape,
        filter_shape,
        grinder_calibration: None,
        memo: opt_str(args, "memo"),
    };
    match repo.create_equipment(req).await {
        Ok(created) => ToolExecutionOutcome {
            tool_name: "create_equipment".into(),
            summary: format!("기물 '{}' 등록됨", created.name),
            result_json: serde_json::to_value(&created).unwrap_or_else(|_| json!({})),
            mutated: true,
            is_error: false,
        },
        Err(e) => err_outcome("create_equipment", e.to_string()),
    }
}

async fn exec_update_equipment(repo: &SqliteRepository, args: &Value) -> ToolExecutionOutcome {
    let Some(id_str) = opt_str(args, "id") else {
        return err_outcome("update_equipment", "Field 'id' is required.");
    };
    let Ok(id) = Uuid::parse_str(&id_str) else {
        return err_outcome("update_equipment", format!("Invalid UUID: {id_str}"));
    };
    let existing = match repo.get_equipment(id).await {
        Ok(e) => e,
        Err(e) => return err_outcome("update_equipment", e.to_string()),
    };

    let kind = opt_str(args, "kind")
        .and_then(|s| s.parse::<EquipmentKind>().ok())
        .unwrap_or(existing.kind);
    let dripper_shape = match args.get("dripper_shape") {
        None => existing.dripper_shape,
        Some(Value::Null) => None,
        Some(Value::String(s)) => s.parse::<DripperShape>().ok().or(existing.dripper_shape),
        Some(_) => existing.dripper_shape,
    };
    let filter_shape = match args.get("filter_shape") {
        None => existing.filter_shape,
        Some(Value::Null) => None,
        Some(Value::String(s)) => s.parse::<FilterShape>().ok().or(existing.filter_shape),
        Some(_) => existing.filter_shape,
    };

    let req = UpdateEquipmentRequest {
        kind,
        name: opt_str(args, "name").unwrap_or(existing.name),
        is_switch: args
            .get("is_switch")
            .and_then(Value::as_bool)
            .unwrap_or(existing.is_switch),
        dripper_shape,
        filter_shape,
        grinder_calibration: existing.grinder_calibration,
        memo: patch_opt_str(args, "memo", &existing.memo),
    };
    match repo.update_equipment(id, req).await {
        Ok(updated) => ToolExecutionOutcome {
            tool_name: "update_equipment".into(),
            summary: format!("기물 '{}' 수정됨", updated.name),
            result_json: serde_json::to_value(&updated).unwrap_or_else(|_| json!({})),
            mutated: true,
            is_error: false,
        },
        Err(e) => err_outcome("update_equipment", e.to_string()),
    }
}

async fn exec_create_brewing_note(repo: &SqliteRepository, args: &Value) -> ToolExecutionOutcome {
    let recipe_id = if let Some(id_str) = opt_str(args, "recipe_id") {
        match Uuid::parse_str(&id_str) {
            Ok(id) => id,
            Err(_) => {
                return err_outcome(
                    "create_brewing_note",
                    format!("Invalid recipe_id: {id_str}"),
                );
            }
        }
    } else if let Some(rname) = opt_str(args, "recipe_name").map(|s| s.to_lowercase()) {
        match repo.list_recipes().await {
            Ok(list) => match list
                .into_iter()
                .find(|r| r.name.to_lowercase().contains(&rname))
            {
                Some(r) => r.id,
                None => {
                    return err_outcome(
                        "create_brewing_note",
                        format!("Recipe not found for '{rname}'"),
                    );
                }
            },
            Err(e) => return err_outcome("create_brewing_note", e.to_string()),
        }
    } else {
        return err_outcome(
            "create_brewing_note",
            "Provide either 'recipe_id' or 'recipe_name'.",
        );
    };

    let Some(bean_name) = opt_str(args, "bean_name") else {
        return err_outcome("create_brewing_note", "Field 'bean_name' is required.");
    };
    let Some(grinder_setting) = opt_str(args, "grinder_setting") else {
        return err_outcome(
            "create_brewing_note",
            "Field 'grinder_setting' is required.",
        );
    };
    let Some(water_temp_c) = args.get("water_temp_c").and_then(Value::as_f64) else {
        return err_outcome(
            "create_brewing_note",
            "Field 'water_temp_c' must be a number.",
        );
    };
    let Some(actual_coffee_g) = args.get("actual_coffee_g").and_then(Value::as_f64) else {
        return err_outcome(
            "create_brewing_note",
            "Field 'actual_coffee_g' must be a number.",
        );
    };
    let Some(actual_water_g) = args.get("actual_water_g").and_then(Value::as_f64) else {
        return err_outcome(
            "create_brewing_note",
            "Field 'actual_water_g' must be a number.",
        );
    };

    let roast_level = opt_str(args, "roast_level")
        .and_then(|s| s.parse::<RoastLevel>().ok())
        .unwrap_or(RoastLevel::MediumLight);
    let score_system = opt_str(args, "score_system")
        .and_then(|s| s.parse::<ScoreSystem>().ok())
        .unwrap_or(ScoreSystem::Standard);
    let bean_id = opt_str(args, "bean_id").and_then(|s| Uuid::parse_str(&s).ok());

    let req = CreateCuppingNoteRequest {
        recipe_id,
        brewed_at: None,
        consumed_date: opt_str(args, "consumed_date"),
        bean_id,
        bean_name,
        roastery: opt_str(args, "roastery"),
        roast_date: opt_str(args, "roast_date"),
        roast_level,
        actual_grinder: opt_str(args, "actual_grinder"),
        actual_filter: opt_str(args, "actual_filter"),
        grinder_setting,
        actual_micron: args
            .get("actual_micron")
            .and_then(Value::as_u64)
            .and_then(|n| u32::try_from(n).ok()),
        water_temp_c,
        total_time_sec: args
            .get("total_time_sec")
            .and_then(Value::as_u64)
            .and_then(|n| u32::try_from(n).ok()),
        actual_coffee_g,
        actual_water_g,
        actual_yield_g: args.get("actual_yield_g").and_then(Value::as_f64),
        tds_percent: args.get("tds_percent").and_then(Value::as_f64),
        scores: CuppingScores {
            system: score_system,
            aroma: args.get("aroma").and_then(Value::as_f64).unwrap_or(3.0),
            acidity: args.get("acidity").and_then(Value::as_f64).unwrap_or(3.0),
            sweetness: args.get("sweetness").and_then(Value::as_f64).unwrap_or(3.0),
            bitterness: args
                .get("bitterness")
                .and_then(Value::as_f64)
                .unwrap_or(3.0),
            body: args.get("body").and_then(Value::as_f64).unwrap_or(3.0),
            overall_score: args
                .get("overall_score")
                .and_then(Value::as_f64)
                .unwrap_or(80.0),
            coe: if score_system == ScoreSystem::Coe {
                Some(CoeScores::default())
            } else {
                None
            },
        },
        tasting_notes: opt_str(args, "tasting_notes"),
        cupping_memo: opt_str(args, "cupping_memo"),
    };

    match repo.create_note(req).await {
        Ok(created) => ToolExecutionOutcome {
            tool_name: "create_brewing_note".into(),
            summary: format!("브루잉 노트 '{}' 등록됨", created.bean_name),
            result_json: serde_json::to_value(&created).unwrap_or_else(|_| json!({})),
            mutated: true,
            is_error: false,
        },
        Err(e) => err_outcome("create_brewing_note", e.to_string()),
    }
}

async fn exec_update_brewing_note(repo: &SqliteRepository, args: &Value) -> ToolExecutionOutcome {
    let Some(id_str) = opt_str(args, "id") else {
        return err_outcome("update_brewing_note", "Field 'id' is required.");
    };
    let Ok(id) = Uuid::parse_str(&id_str) else {
        return err_outcome("update_brewing_note", format!("Invalid UUID: {id_str}"));
    };
    let existing = match repo.get_note(id).await {
        Ok(n) => n,
        Err(e) => return err_outcome("update_brewing_note", e.to_string()),
    };

    let roast_level = opt_str(args, "roast_level")
        .and_then(|s| s.parse::<RoastLevel>().ok())
        .unwrap_or(existing.roast_level);
    let score_system = opt_str(args, "score_system")
        .and_then(|s| s.parse::<ScoreSystem>().ok())
        .unwrap_or(existing.scores.system);

    let req = UpdateCuppingNoteRequest {
        recipe_id: existing.recipe_id,
        brewed_at: existing.brewed_at,
        consumed_date: patch_opt_str(args, "consumed_date", &existing.consumed_date),
        bean_id: existing.bean_id,
        bean_name: opt_str(args, "bean_name").unwrap_or(existing.bean_name),
        roastery: patch_opt_str(args, "roastery", &existing.roastery),
        roast_date: patch_opt_str(args, "roast_date", &existing.roast_date),
        roast_level,
        actual_grinder: patch_opt_str(args, "actual_grinder", &existing.actual_grinder),
        actual_filter: patch_opt_str(args, "actual_filter", &existing.actual_filter),
        grinder_setting: opt_str(args, "grinder_setting").unwrap_or(existing.grinder_setting),
        actual_micron: patch_opt_u32(args, "actual_micron", existing.actual_micron),
        water_temp_c: args
            .get("water_temp_c")
            .and_then(Value::as_f64)
            .unwrap_or(existing.water_temp_c),
        total_time_sec: patch_opt_u32(args, "total_time_sec", existing.total_time_sec),
        actual_coffee_g: args
            .get("actual_coffee_g")
            .and_then(Value::as_f64)
            .unwrap_or(existing.actual_coffee_g),
        actual_water_g: args
            .get("actual_water_g")
            .and_then(Value::as_f64)
            .unwrap_or(existing.actual_water_g),
        actual_yield_g: patch_opt_f64(args, "actual_yield_g", existing.actual_yield_g),
        tds_percent: patch_opt_f64(args, "tds_percent", existing.tds_percent),
        scores: CuppingScores {
            system: score_system,
            aroma: args
                .get("aroma")
                .and_then(Value::as_f64)
                .unwrap_or(existing.scores.aroma),
            acidity: args
                .get("acidity")
                .and_then(Value::as_f64)
                .unwrap_or(existing.scores.acidity),
            sweetness: args
                .get("sweetness")
                .and_then(Value::as_f64)
                .unwrap_or(existing.scores.sweetness),
            bitterness: args
                .get("bitterness")
                .and_then(Value::as_f64)
                .unwrap_or(existing.scores.bitterness),
            body: args
                .get("body")
                .and_then(Value::as_f64)
                .unwrap_or(existing.scores.body),
            overall_score: args
                .get("overall_score")
                .and_then(Value::as_f64)
                .unwrap_or(existing.scores.overall_score),
            coe: existing.scores.coe,
        },
        tasting_notes: patch_opt_str(args, "tasting_notes", &existing.tasting_notes),
        cupping_memo: patch_opt_str(args, "cupping_memo", &existing.cupping_memo),
    };

    match repo.update_note(id, req).await {
        Ok(updated) => ToolExecutionOutcome {
            tool_name: "update_brewing_note".into(),
            summary: format!("브루잉 노트 '{}' 수정됨", updated.bean_name),
            result_json: serde_json::to_value(&updated).unwrap_or_else(|_| json!({})),
            mutated: true,
            is_error: false,
        },
        Err(e) => err_outcome("update_brewing_note", e.to_string()),
    }
}
