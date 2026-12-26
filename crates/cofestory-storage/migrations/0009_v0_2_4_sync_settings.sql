CREATE TABLE IF NOT EXISTS sync_settings (
    id INTEGER PRIMARY KEY CHECK (id = 1),
    trigger_mode TEXT NOT NULL DEFAULT 'manual',
    active_provider TEXT,
    backend_config_json TEXT,
    quota_paused_date TEXT,
    quota_last_status INTEGER,
    quota_last_message TEXT,
    quota_override_date TEXT,
    last_synced_at TEXT,
    last_sync_error TEXT,
    updated_at TEXT NOT NULL
);
