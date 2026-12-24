-- Adds the switch of CALL, for every engine (WriteKind,
-- crates/dialects/src/classify.rs; docs/roadmaps/DUCKDB.md, decision 28): a
-- procedure of MySQL and MariaDB, a table function of DuckDB.
INSERT INTO write_kinds (key) VALUES ('call');
