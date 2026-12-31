use serde_json::{Value, json};

fn recipes_path() -> Value {
    json!({
        "get": {
            "operationId": "listRecipes",
            "summary": "List all saved brewing recipes",
            "responses": { "200": { "description": "Array of recipes" } }
        },
        "post": {
            "operationId": "createRecipe",
            "summary": "Create a new pour-over brewing recipe",
            "requestBody": {
                "required": true,
                "content": {
                    "application/json": {
                        "schema": {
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
                                "description": { "type": "string" },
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
                                        "required": ["step_order", "water_g", "interval_sec"]
                                    }
                                }
                            }
                        }
                    }
                }
            },
            "responses": { "201": { "description": "Created recipe" } }
        }
    })
}

fn beans_path() -> Value {
    json!({
        "get": {
            "operationId": "listBeans",
            "summary": "List saved coffee beans",
            "responses": { "200": { "description": "Array of beans" } }
        },
        "post": {
            "operationId": "createBean",
            "summary": "Register a new coffee bean product",
            "requestBody": {
                "required": true,
                "content": {
                    "application/json": {
                        "schema": {
                            "type": "object",
                            "required": ["name"],
                            "properties": {
                                "name": { "type": "string" },
                                "bean_type": { "type": "string", "enum": ["single", "blend"] },
                                "roastery": { "type": "string" },
                                "roast_date": { "type": "string" },
                                "roast_level": { "type": "string" },
                                "flavor_notes": { "type": "string" },
                                "country": { "type": "string" },
                                "region": { "type": "string" },
                                "farm": { "type": "string" },
                                "producer": { "type": "string" },
                                "variety": { "type": "string" },
                                "process": { "type": "string" },
                                "altitude": { "type": "string" },
                                "memo": { "type": "string" }
                            }
                        }
                    }
                }
            },
            "responses": { "201": { "description": "Created bean" } }
        }
    })
}

fn equipment_path() -> Value {
    json!({
        "get": {
            "operationId": "listEquipment",
            "summary": "List registered grinders, drippers, and filters",
            "parameters": [
                { "name": "kind", "in": "query", "schema": { "type": "string", "enum": ["grinder", "dripper", "filter"] } }
            ],
            "responses": { "200": { "description": "Array of equipment items" } }
        },
        "post": {
            "operationId": "createEquipment",
            "summary": "Register a new grinder, dripper, or filter",
            "requestBody": {
                "required": true,
                "content": {
                    "application/json": {
                        "schema": {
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
                        }
                    }
                }
            },
            "responses": { "201": { "description": "Created equipment" } }
        }
    })
}

/// Generates an OpenAPI 3.1.0 specification for ChatGPT Custom GPT Actions and REST clients.
pub fn build_openapi_spec(server_url: &str) -> Value {
    json!({
        "openapi": "3.1.0",
        "info": {
            "title": "CofeStory API",
            "version": env!("CARGO_PKG_VERSION"),
            "description": "Personal pour-over recipe, coffee bean, brewing equipment, and brewing note API for CofeStory. Compatible with ChatGPT Custom GPT Actions."
        },
        "servers": [{ "url": server_url }],
        "paths": {
            "/api/recipes": recipes_path(),
            "/api/recipes/{id}": {
                "get": {
                    "operationId": "getRecipe",
                    "summary": "Get full details of a brewing recipe",
                    "parameters": [
                        { "name": "id", "in": "path", "required": true, "schema": { "type": "string" } }
                    ],
                    "responses": {
                        "200": { "description": "Recipe details" },
                        "404": { "description": "Recipe not found" }
                    }
                }
            },
            "/api/beans": beans_path(),
            "/api/equipment": equipment_path(),
            "/api/notes": {
                "get": {
                    "operationId": "listBrewingNotes",
                    "summary": "List brewing/cupping notes",
                    "parameters": [
                        { "name": "q", "in": "query", "schema": { "type": "string" } }
                    ],
                    "responses": { "200": { "description": "Array of brewing notes" } }
                }
            }
        }
    })
}
