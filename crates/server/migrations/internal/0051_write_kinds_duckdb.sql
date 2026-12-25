-- Adds the write switches of DuckDB (WriteKind, crates/dialects/src/classify.rs;
-- docs/roadmaps/DUCKDB.md, decisions 3, 13, 14 and 24): the schemas, the files
-- written, the extensions, the secrets kept in the data folder, the settings
-- of security.
INSERT INTO write_kinds (key) VALUES
    ('schemas'), ('file_write'), ('extensions'), ('persistent_secrets'), ('security_settings');
