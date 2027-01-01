-- CofeStory v0.4.4: Permanent bean archive numbers and a global DB revision counter.

-- 1. Bean archive numbers (assigned once, never reused).
ALTER TABLE beans ADD COLUMN archive_number INTEGER;

UPDATE beans
SET archive_number = ranked.rn
FROM (
    SELECT id, ROW_NUMBER() OVER (ORDER BY created_at ASC, id ASC) AS rn
    FROM beans
) AS ranked
WHERE beans.id = ranked.id
  AND beans.archive_number IS NULL;

CREATE TABLE IF NOT EXISTS app_sequences (
    seq_name TEXT PRIMARY KEY,
    next_value INTEGER NOT NULL
);

INSERT OR IGNORE INTO app_sequences (seq_name, next_value)
VALUES ('bean_archive_number', COALESCE((SELECT MAX(archive_number) FROM beans), 0) + 1);

-- 2. Monotonic revision bumped by triggers on every user-visible data change.
CREATE TABLE IF NOT EXISTS db_revision (
    id INTEGER PRIMARY KEY CHECK (id = 1),
    rev INTEGER NOT NULL DEFAULT 1,
    updated_at TEXT NOT NULL
);

INSERT OR IGNORE INTO db_revision (id, rev, updated_at)
VALUES (1, 1, strftime('%Y-%m-%dT%H:%M:%fZ', 'now'));

CREATE TRIGGER IF NOT EXISTS trg_recipes_rev_insert AFTER INSERT ON recipes
BEGIN
    UPDATE db_revision SET rev = rev + 1, updated_at = strftime('%Y-%m-%dT%H:%M:%fZ', 'now') WHERE id = 1;
END;

CREATE TRIGGER IF NOT EXISTS trg_recipes_rev_update AFTER UPDATE ON recipes
BEGIN
    UPDATE db_revision SET rev = rev + 1, updated_at = strftime('%Y-%m-%dT%H:%M:%fZ', 'now') WHERE id = 1;
END;

CREATE TRIGGER IF NOT EXISTS trg_recipes_rev_delete AFTER DELETE ON recipes
BEGIN
    UPDATE db_revision SET rev = rev + 1, updated_at = strftime('%Y-%m-%dT%H:%M:%fZ', 'now') WHERE id = 1;
END;

CREATE TRIGGER IF NOT EXISTS trg_cupping_notes_rev_insert AFTER INSERT ON cupping_notes
BEGIN
    UPDATE db_revision SET rev = rev + 1, updated_at = strftime('%Y-%m-%dT%H:%M:%fZ', 'now') WHERE id = 1;
END;

CREATE TRIGGER IF NOT EXISTS trg_cupping_notes_rev_update AFTER UPDATE ON cupping_notes
BEGIN
    UPDATE db_revision SET rev = rev + 1, updated_at = strftime('%Y-%m-%dT%H:%M:%fZ', 'now') WHERE id = 1;
END;

CREATE TRIGGER IF NOT EXISTS trg_cupping_notes_rev_delete AFTER DELETE ON cupping_notes
BEGIN
    UPDATE db_revision SET rev = rev + 1, updated_at = strftime('%Y-%m-%dT%H:%M:%fZ', 'now') WHERE id = 1;
END;

CREATE TRIGGER IF NOT EXISTS trg_equipment_rev_insert AFTER INSERT ON equipment
BEGIN
    UPDATE db_revision SET rev = rev + 1, updated_at = strftime('%Y-%m-%dT%H:%M:%fZ', 'now') WHERE id = 1;
END;

CREATE TRIGGER IF NOT EXISTS trg_equipment_rev_update AFTER UPDATE ON equipment
BEGIN
    UPDATE db_revision SET rev = rev + 1, updated_at = strftime('%Y-%m-%dT%H:%M:%fZ', 'now') WHERE id = 1;
END;

CREATE TRIGGER IF NOT EXISTS trg_equipment_rev_delete AFTER DELETE ON equipment
BEGIN
    UPDATE db_revision SET rev = rev + 1, updated_at = strftime('%Y-%m-%dT%H:%M:%fZ', 'now') WHERE id = 1;
END;

CREATE TRIGGER IF NOT EXISTS trg_beans_rev_insert AFTER INSERT ON beans
BEGIN
    UPDATE db_revision SET rev = rev + 1, updated_at = strftime('%Y-%m-%dT%H:%M:%fZ', 'now') WHERE id = 1;
END;

CREATE TRIGGER IF NOT EXISTS trg_beans_rev_update AFTER UPDATE ON beans
BEGIN
    UPDATE db_revision SET rev = rev + 1, updated_at = strftime('%Y-%m-%dT%H:%M:%fZ', 'now') WHERE id = 1;
END;

CREATE TRIGGER IF NOT EXISTS trg_beans_rev_delete AFTER DELETE ON beans
BEGIN
    UPDATE db_revision SET rev = rev + 1, updated_at = strftime('%Y-%m-%dT%H:%M:%fZ', 'now') WHERE id = 1;
END;

CREATE TRIGGER IF NOT EXISTS trg_roasteries_rev_insert AFTER INSERT ON roasteries
BEGIN
    UPDATE db_revision SET rev = rev + 1, updated_at = strftime('%Y-%m-%dT%H:%M:%fZ', 'now') WHERE id = 1;
END;

CREATE TRIGGER IF NOT EXISTS trg_roasteries_rev_update AFTER UPDATE ON roasteries
BEGIN
    UPDATE db_revision SET rev = rev + 1, updated_at = strftime('%Y-%m-%dT%H:%M:%fZ', 'now') WHERE id = 1;
END;

CREATE TRIGGER IF NOT EXISTS trg_roasteries_rev_delete AFTER DELETE ON roasteries
BEGIN
    UPDATE db_revision SET rev = rev + 1, updated_at = strftime('%Y-%m-%dT%H:%M:%fZ', 'now') WHERE id = 1;
END;

CREATE TRIGGER IF NOT EXISTS trg_user_preferences_rev_insert AFTER INSERT ON user_preferences
BEGIN
    UPDATE db_revision SET rev = rev + 1, updated_at = strftime('%Y-%m-%dT%H:%M:%fZ', 'now') WHERE id = 1;
END;

CREATE TRIGGER IF NOT EXISTS trg_user_preferences_rev_update AFTER UPDATE ON user_preferences
BEGIN
    UPDATE db_revision SET rev = rev + 1, updated_at = strftime('%Y-%m-%dT%H:%M:%fZ', 'now') WHERE id = 1;
END;

CREATE TRIGGER IF NOT EXISTS trg_user_preferences_rev_delete AFTER DELETE ON user_preferences
BEGIN
    UPDATE db_revision SET rev = rev + 1, updated_at = strftime('%Y-%m-%dT%H:%M:%fZ', 'now') WHERE id = 1;
END;
