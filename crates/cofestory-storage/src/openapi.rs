use serde_json::{Map, Value, json};

fn id_param(desc: &str) -> Value {
    json!({
        "name": "id",
        "in": "path",
        "required": true,
        "description": desc,
        "schema": { "type": "string", "format": "uuid" }
    })
}

fn pour_step_schema() -> Value {
    json!({
        "type": "object",
        "required": ["water_g"],
        "properties": {
            "step_order": { "type": "integer" },
            "water_g": { "type": "number" },
            "interval_sec": { "type": "integer" },
            "flow_rate_g_per_sec": { "type": "number" },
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
            "name": { "type": "string" },
            "amount": { "type": "number" },
            "unit": { "type": "string", "default": "g" },
            "temp_c": { "type": "number" },
            "timing": { "type": "string", "enum": ["before_brew", "after_brew"], "default": "after_brew" },
            "note": { "type": "string" }
        }
    })
}

fn recipe_body_schema(require_core: bool) -> Value {
    let mut obj = json!({
        "type": "object",
        "properties": {
            "name": { "type": "string" },
            "dripper": { "type": "string" },
            "grinder": { "type": "string" },
            "filter": { "type": "string" },
            "brew_style": { "type": "string", "enum": ["hot", "iced"] },
            "recipe_category": { "type": "string", "enum": ["filter", "variation"] },
            "additives": { "type": "array", "items": additive_schema() },
            "ice_g": { "type": "number" },
            "is_switch_dripper": { "type": "boolean" },
            "ref_coffee_g": { "type": "number" },
            "ref_yield_g": { "type": "number" },
            "ref_yield_max_g": { "type": "number" },
            "total_time_min_sec": { "type": "integer" },
            "total_time_max_sec": { "type": "integer" },
            "water_temp_min_c": { "type": "number" },
            "water_temp_max_c": { "type": "number" },
            "description": { "type": "string" },
            "memo": { "type": "string" },
            "pours": { "type": "array", "items": pour_step_schema() }
        }
    });
    if require_core && let Some(m) = obj.as_object_mut() {
        m.insert(
            "required".into(),
            json!(["name", "dripper", "ref_coffee_g", "pours"]),
        );
    }
    obj
}

fn bean_body_schema(require_name: bool) -> Value {
    let mut obj = json!({
        "type": "object",
        "properties": {
            "name": { "type": "string" },
            "bean_type": { "type": "string", "enum": ["single", "blend"] },
            "roastery": { "type": "string" },
            "roast_date": { "type": "string" },
            "roast_level": { "type": "string", "enum": ["light", "medium_light", "medium", "medium_dark", "dark"] },
            "flavor_notes": { "type": "string" },
            "is_archived": { "type": "boolean" },
            "country": { "type": "string" },
            "region": { "type": "string" },
            "farm": { "type": "string" },
            "producer": { "type": "string" },
            "variety": { "type": "string" },
            "process": { "type": "string" },
            "altitude": { "type": "string" },
            "memo": { "type": "string" }
        }
    });
    if require_name && let Some(m) = obj.as_object_mut() {
        m.insert("required".into(), json!(["name"]));
    }
    obj
}

fn equipment_body_schema(require_core: bool) -> Value {
    let mut obj = json!({
        "type": "object",
        "properties": {
            "kind": { "type": "string", "enum": ["grinder", "dripper", "filter"] },
            "name": { "type": "string" },
            "is_switch": { "type": "boolean" },
            "dripper_shape": { "type": "string", "enum": ["cone", "flat_bottom", "hybrid"] },
            "filter_shape": { "type": "string", "enum": ["cone", "flat_bottom"] },
            "memo": { "type": "string" }
        }
    });
    if require_core && let Some(m) = obj.as_object_mut() {
        m.insert("required".into(), json!(["kind", "name"]));
    }
    obj
}

fn note_body_schema(require_core: bool) -> Value {
    let mut obj = json!({
        "type": "object",
        "properties": {
            "recipe_id": { "type": "string", "format": "uuid" },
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
            "tasting_notes": { "type": "string" },
            "cupping_memo": { "type": "string" }
        }
    });
    if require_core && let Some(m) = obj.as_object_mut() {
        m.insert(
            "required".into(),
            json!([
                "recipe_id",
                "bean_name",
                "grinder_setting",
                "water_temp_c",
                "actual_coffee_g",
                "actual_water_g"
            ]),
        );
    }
    obj
}

/// Generates an OpenAPI 3.1.0 specification for ChatGPT Custom GPT Actions and REST clients.
///
/// Targets the AI-scoped `/api/ai/v1/*` endpoints (no DELETE endpoints are ever exposed).
/// When `read_only` is `true`, only GET operations are included.
pub fn build_openapi_spec(server_url: &str, read_only: bool, require_bearer_auth: bool) -> Value {
    let mut paths = Map::new();

    // Recipes
    let mut recipes_col = Map::new();
    recipes_col.insert(
        "get".into(),
        json!({
            "operationId": "listRecipes",
            "summary": "List saved pour-over brewing recipes",
            "responses": { "200": { "description": "Array of recipes" } }
        }),
    );
    if !read_only {
        recipes_col.insert(
            "post".into(),
            json!({
                "operationId": "createRecipe",
                "summary": "Create a new pour-over brewing recipe",
                "requestBody": {
                    "required": true,
                    "content": { "application/json": { "schema": recipe_body_schema(true) } }
                },
                "responses": { "201": { "description": "Created recipe" } }
            }),
        );
    }
    paths.insert("/api/ai/v1/recipes".into(), Value::Object(recipes_col));

    let mut recipes_item = Map::new();
    recipes_item.insert(
        "get".into(),
        json!({
            "operationId": "getRecipe",
            "summary": "Get full details of a brewing recipe",
            "parameters": [id_param("Recipe UUID")],
            "responses": { "200": { "description": "Recipe details" }, "404": { "description": "Not found" } }
        }),
    );
    if !read_only {
        recipes_item.insert(
            "put".into(),
            json!({
                "operationId": "updateRecipe",
                "summary": "Update an existing brewing recipe",
                "parameters": [id_param("Recipe UUID")],
                "requestBody": {
                    "required": true,
                    "content": { "application/json": { "schema": recipe_body_schema(false) } }
                },
                "responses": { "200": { "description": "Updated recipe" } }
            }),
        );
    }
    paths.insert(
        "/api/ai/v1/recipes/{id}".into(),
        Value::Object(recipes_item),
    );

    // Beans
    let mut beans_col = Map::new();
    beans_col.insert(
        "get".into(),
        json!({
            "operationId": "listBeans",
            "summary": "List saved coffee beans",
            "parameters": [{
                "name": "archive_number",
                "in": "query",
                "required": false,
                "description": "Filter by auto-assigned archive number (e.g. 1 for #1)",
                "schema": { "type": "integer", "minimum": 1 }
            }],
            "responses": { "200": { "description": "Array of beans" } }
        }),
    );
    if !read_only {
        beans_col.insert(
            "post".into(),
            json!({
                "operationId": "createBean",
                "summary": "Register a new coffee bean",
                "requestBody": {
                    "required": true,
                    "content": { "application/json": { "schema": bean_body_schema(true) } }
                },
                "responses": { "201": { "description": "Created bean" } }
            }),
        );
    }
    paths.insert("/api/ai/v1/beans".into(), Value::Object(beans_col));

    let mut beans_item = Map::new();
    beans_item.insert(
        "get".into(),
        json!({
            "operationId": "getBean",
            "summary": "Get a single coffee bean by UUID or archive number",
            "parameters": [{
                "name": "id",
                "in": "path",
                "required": true,
                "description": "Bean UUID or archive number (e.g. 1 or #1)",
                "schema": { "type": "string" }
            }],
            "responses": { "200": { "description": "Bean details" }, "404": { "description": "Not found" } }
        }),
    );
    if !read_only {
        beans_item.insert(
            "put".into(),
            json!({
                "operationId": "updateBean",
                "summary": "Update an existing coffee bean",
                "parameters": [id_param("Bean UUID")],
                "requestBody": {
                    "required": true,
                    "content": { "application/json": { "schema": bean_body_schema(false) } }
                },
                "responses": { "200": { "description": "Updated bean" } }
            }),
        );
    }
    paths.insert("/api/ai/v1/beans/{id}".into(), Value::Object(beans_item));

    // Equipment
    let mut eq_col = Map::new();
    eq_col.insert(
        "get".into(),
        json!({
            "operationId": "listEquipment",
            "summary": "List registered grinders, drippers, and filters",
            "parameters": [
                { "name": "kind", "in": "query", "schema": { "type": "string", "enum": ["grinder", "dripper", "filter"] } }
            ],
            "responses": { "200": { "description": "Array of equipment" } }
        }),
    );
    if !read_only {
        eq_col.insert(
            "post".into(),
            json!({
                "operationId": "createEquipment",
                "summary": "Register new brewing equipment",
                "requestBody": {
                    "required": true,
                    "content": { "application/json": { "schema": equipment_body_schema(true) } }
                },
                "responses": { "201": { "description": "Created equipment" } }
            }),
        );
    }
    paths.insert("/api/ai/v1/equipment".into(), Value::Object(eq_col));

    if !read_only {
        paths.insert(
            "/api/ai/v1/equipment/{id}".into(),
            json!({
                "put": {
                    "operationId": "updateEquipment",
                    "summary": "Update existing brewing equipment",
                    "parameters": [id_param("Equipment UUID")],
                    "requestBody": {
                        "required": true,
                        "content": { "application/json": { "schema": equipment_body_schema(false) } }
                    },
                    "responses": { "200": { "description": "Updated equipment" } }
                }
            }),
        );
    }

    // Brewing notes
    let mut notes_col = Map::new();
    notes_col.insert(
        "get".into(),
        json!({
            "operationId": "listBrewingNotes",
            "summary": "List brewing/cupping notes",
            "parameters": [{ "name": "q", "in": "query", "schema": { "type": "string" } }],
            "responses": { "200": { "description": "Array of brewing notes" } }
        }),
    );
    if !read_only {
        notes_col.insert(
            "post".into(),
            json!({
                "operationId": "createBrewingNote",
                "summary": "Create a new brewing/cupping note",
                "requestBody": {
                    "required": true,
                    "content": { "application/json": { "schema": note_body_schema(true) } }
                },
                "responses": { "201": { "description": "Created brewing note" } }
            }),
        );
    }
    paths.insert("/api/ai/v1/notes".into(), Value::Object(notes_col));

    let mut notes_item = Map::new();
    notes_item.insert(
        "get".into(),
        json!({
            "operationId": "getBrewingNote",
            "summary": "Get a single brewing/cupping note by ID",
            "parameters": [id_param("Brewing note UUID")],
            "responses": { "200": { "description": "Note details" }, "404": { "description": "Not found" } }
        }),
    );
    if !read_only {
        notes_item.insert(
            "put".into(),
            json!({
                "operationId": "updateBrewingNote",
                "summary": "Update an existing brewing/cupping note",
                "parameters": [id_param("Brewing note UUID")],
                "requestBody": {
                    "required": true,
                    "content": { "application/json": { "schema": note_body_schema(false) } }
                },
                "responses": { "200": { "description": "Updated note" } }
            }),
        );
    }
    paths.insert("/api/ai/v1/notes/{id}".into(), Value::Object(notes_item));

    // Roasteries (read-only list)
    paths.insert(
        "/api/ai/v1/roasteries".into(),
        json!({
            "get": {
                "operationId": "listRoasteries",
                "summary": "List registered roasteries",
                "responses": { "200": { "description": "Array of roasteries" } }
            }
        }),
    );

    let mut spec = json!({
        "openapi": "3.1.0",
        "info": {
            "title": "CofeStory AI API",
            "version": env!("CARGO_PKG_VERSION"),
            "description": if read_only {
                "Read-only personal pour-over recipe, coffee bean, equipment, and brewing note API for CofeStory. Delete endpoints are never exposed."
            } else {
                "Personal pour-over recipe, coffee bean, equipment, and brewing note API for CofeStory (read/create/update; delete endpoints are never exposed)."
            }
        },
        "servers": [{ "url": server_url }],
        "paths": Value::Object(paths)
    });

    if require_bearer_auth && let Some(obj) = spec.as_object_mut() {
        obj.insert(
            "components".into(),
            json!({
                "securitySchemes": {
                    "bearerAuth": {
                        "type": "http",
                        "scheme": "bearer"
                    }
                }
            }),
        );
        obj.insert("security".into(), json!([{ "bearerAuth": [] }]));
    }

    spec
}
