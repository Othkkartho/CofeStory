CREATE TABLE IF NOT EXISTS equipment (
    id TEXT PRIMARY KEY NOT NULL,
    kind TEXT NOT NULL,
    name TEXT NOT NULL,
    is_switch INTEGER NOT NULL DEFAULT 0,
    memo TEXT,
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL,
    is_deleted INTEGER NOT NULL DEFAULT 0
);

CREATE INDEX IF NOT EXISTS idx_equipment_kind_sync
    ON equipment (kind, is_deleted, updated_at);

CREATE TABLE IF NOT EXISTS beans (
    id TEXT PRIMARY KEY NOT NULL,
    name TEXT NOT NULL,
    roastery TEXT,
    roast_date TEXT,
    roast_level TEXT,
    memo TEXT,
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL,
    is_deleted INTEGER NOT NULL DEFAULT 0
);

CREATE INDEX IF NOT EXISTS idx_beans_sync
    ON beans (is_deleted, updated_at);

ALTER TABLE recipes ADD COLUMN filter TEXT;
ALTER TABLE recipes ADD COLUMN is_switch_dripper INTEGER NOT NULL DEFAULT 0;
ALTER TABLE recipes ADD COLUMN grind_json TEXT;
ALTER TABLE recipes ADD COLUMN water_temp_min_c REAL;
ALTER TABLE recipes ADD COLUMN water_temp_max_c REAL;

ALTER TABLE cupping_notes ADD COLUMN bean_id TEXT;
ALTER TABLE cupping_notes ADD COLUMN roast_date TEXT;
ALTER TABLE cupping_notes ADD COLUMN actual_grinder TEXT;
ALTER TABLE cupping_notes ADD COLUMN actual_filter TEXT;
ALTER TABLE cupping_notes ADD COLUMN actual_micron INTEGER;
ALTER TABLE cupping_notes ADD COLUMN actual_yield_g REAL;
