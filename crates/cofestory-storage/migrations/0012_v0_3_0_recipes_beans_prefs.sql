-- CofeStory v0.3.0: Recipe description & water recommendation,
-- Bean 4-category extended fields (Crop Info, Roast Info, Bean Qualities),
-- and cross-restart persistent user preferences.

ALTER TABLE recipes ADD COLUMN description TEXT;
ALTER TABLE recipes ADD COLUMN water_rec_kind TEXT;
ALTER TABLE recipes ADD COLUMN water_rec_value TEXT;

ALTER TABLE beans ADD COLUMN country TEXT;
ALTER TABLE beans ADD COLUMN variety TEXT;
ALTER TABLE beans ADD COLUMN process TEXT;
ALTER TABLE beans ADD COLUMN crop_lot_id TEXT;
ALTER TABLE beans ADD COLUMN crop_year TEXT;
ALTER TABLE beans ADD COLUMN harvest_date TEXT;
ALTER TABLE beans ADD COLUMN roaster_type TEXT;
ALTER TABLE beans ADD COLUMN roast_lot_id TEXT;
ALTER TABLE beans ADD COLUMN roast_duration TEXT;
ALTER TABLE beans ADD COLUMN roast_color TEXT;
ALTER TABLE beans ADD COLUMN moisture TEXT;
ALTER TABLE beans ADD COLUMN bulk_density TEXT;
ALTER TABLE beans ADD COLUMN true_density TEXT;
ALTER TABLE beans ADD COLUMN avg_bean_diameter TEXT;
ALTER TABLE beans ADD COLUMN screen_size TEXT;
ALTER TABLE beans ADD COLUMN size_grade TEXT;

CREATE TABLE IF NOT EXISTS user_preferences (
    pref_key TEXT PRIMARY KEY,
    value_json TEXT NOT NULL,
    updated_at TEXT NOT NULL
);
