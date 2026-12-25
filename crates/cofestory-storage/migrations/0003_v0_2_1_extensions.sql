ALTER TABLE equipment ADD COLUMN dripper_shape TEXT;
ALTER TABLE equipment ADD COLUMN filter_shape TEXT;

ALTER TABLE beans ADD COLUMN flavor_notes TEXT;
ALTER TABLE beans ADD COLUMN acidity INTEGER;
ALTER TABLE beans ADD COLUMN body INTEGER;
ALTER TABLE beans ADD COLUMN fermentation INTEGER;
ALTER TABLE beans ADD COLUMN recommended_degassing_date TEXT;
ALTER TABLE beans ADD COLUMN is_archived INTEGER NOT NULL DEFAULT 0;
ALTER TABLE beans ADD COLUMN image_data_url TEXT;
ALTER TABLE beans ADD COLUMN purchase_url TEXT;
ALTER TABLE beans ADD COLUMN region TEXT;
ALTER TABLE beans ADD COLUMN farm TEXT;
ALTER TABLE beans ADD COLUMN washing_station TEXT;
ALTER TABLE beans ADD COLUMN producer TEXT;
ALTER TABLE beans ADD COLUMN altitude TEXT;

ALTER TABLE recipes ADD COLUMN ref_yield_g REAL;
