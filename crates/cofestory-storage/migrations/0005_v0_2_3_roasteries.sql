CREATE TABLE IF NOT EXISTS roasteries (
    id TEXT PRIMARY KEY NOT NULL,
    name TEXT NOT NULL,
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL,
    is_deleted INTEGER NOT NULL DEFAULT 0
);

CREATE INDEX IF NOT EXISTS idx_roasteries_active_name ON roasteries (is_deleted, name);
CREATE INDEX IF NOT EXISTS idx_roasteries_updated_at ON roasteries (updated_at);
