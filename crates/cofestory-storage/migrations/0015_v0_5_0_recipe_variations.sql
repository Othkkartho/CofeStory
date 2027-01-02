ALTER TABLE recipes ADD COLUMN recipe_category TEXT NOT NULL DEFAULT 'filter';
ALTER TABLE recipes ADD COLUMN additives_json TEXT NOT NULL DEFAULT '[]';
