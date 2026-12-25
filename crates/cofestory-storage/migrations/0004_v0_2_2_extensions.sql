ALTER TABLE beans ADD COLUMN bean_type TEXT NOT NULL DEFAULT 'single';
ALTER TABLE beans ADD COLUMN blend_components_json TEXT;

ALTER TABLE cupping_notes ADD COLUMN consumed_date TEXT;
