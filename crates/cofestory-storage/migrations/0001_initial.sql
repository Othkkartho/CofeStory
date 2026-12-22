CREATE TABLE IF NOT EXISTS recipes (
    id TEXT PRIMARY KEY NOT NULL,
    name TEXT NOT NULL,
    grinder TEXT NOT NULL,
    dripper TEXT NOT NULL,
    ref_coffee_g REAL NOT NULL,
    pours_json TEXT NOT NULL,
    memo TEXT,
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL,
    is_deleted INTEGER NOT NULL DEFAULT 0
);

CREATE TABLE IF NOT EXISTS cupping_notes (
    id TEXT PRIMARY KEY NOT NULL,
    recipe_id TEXT NOT NULL,
    brewed_at TEXT NOT NULL,
    bean_name TEXT NOT NULL,
    roastery TEXT,
    roast_level TEXT NOT NULL,
    grinder_setting TEXT NOT NULL,
    water_temp_c REAL NOT NULL,
    total_time_sec INTEGER,
    actual_coffee_g REAL NOT NULL,
    actual_water_g REAL NOT NULL,
    scores_json TEXT NOT NULL,
    tasting_notes TEXT,
    next_adjustment TEXT,
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL,
    is_deleted INTEGER NOT NULL DEFAULT 0,
    FOREIGN KEY (recipe_id) REFERENCES recipes(id)
);

CREATE TABLE IF NOT EXISTS app_settings (
    key TEXT PRIMARY KEY NOT NULL,
    value_json TEXT NOT NULL,
    updated_at TEXT NOT NULL
);

CREATE INDEX IF NOT EXISTS idx_recipes_sync
    ON recipes (is_deleted, updated_at);

CREATE INDEX IF NOT EXISTS idx_cupping_notes_recipe_id
    ON cupping_notes (recipe_id);

CREATE INDEX IF NOT EXISTS idx_cupping_notes_brewed_at
    ON cupping_notes (brewed_at DESC);

CREATE INDEX IF NOT EXISTS idx_cupping_notes_sync
    ON cupping_notes (is_deleted, updated_at);
