-- Chart of each result tab (docs/roadmaps/ABSCISSE.md, decisions 2 and 21):
-- JSON, whether it takes the place of the grid, and what is changed in it
-- (`crates/server/src/result_chart.rs`).
ALTER TABLE result_tabs ADD COLUMN chart TEXT NOT NULL DEFAULT '{}' CHECK (json_valid(chart));
