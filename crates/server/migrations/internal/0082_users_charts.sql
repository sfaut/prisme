-- Settings of the charts of a user (docs/roadmaps/ABSCISSE.md, decisions 21,
-- 24 and 26): JSON, the values changed in the preferences and the palettes
-- made by the user (`crates/server/src/chart_settings.rs`).
ALTER TABLE users ADD COLUMN charts TEXT NOT NULL DEFAULT '{}' CHECK (json_valid(charts));
