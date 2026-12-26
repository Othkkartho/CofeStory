-- Track one-time conversion of PourStep.interval_sec from "since previous pour" to "until next pour / finish".
ALTER TABLE recipes ADD COLUMN pour_interval_v2 INTEGER NOT NULL DEFAULT 0;
