-- The current namespace of an editor leaves its JSON array for two columns
-- (docs/roadmaps/NOTEBOOK.md, decision 4), as no engine of Prisme has more
-- than two levels: `["shop"]` is a database in MySQL and ClickHouse, a schema
-- in SQLite; `["ventes", "public"]`, a database (a catalog in DuckDB) and a
-- schema. An editor without a connection has none.

-- Last current database of the query session (a catalog in DuckDB), saved by
-- the session as it changes (src/recorder.rs). Empty string: none, or the
-- engine lacks this level. Emptied with `schema_name` when the editor changes
-- connection, and when one of the two no longer opens.
ALTER TABLE editors ADD COLUMN database_name TEXT NOT NULL DEFAULT '' CHECK (length(database_name) <= 255);
-- Last current schema of the query session. Empty string: none, or the engine
-- lacks this level.
ALTER TABLE editors ADD COLUMN schema_name TEXT NOT NULL DEFAULT '' CHECK (length(schema_name) <= 255);

UPDATE editors SET
    database_name = CASE WHEN connections.engine = 'sqlite' THEN '' ELSE ifnull(namespace ->> 0, '') END,
    schema_name = CASE WHEN connections.engine = 'sqlite' THEN ifnull(namespace ->> 0, '') ELSE ifnull(namespace ->> 1, '') END
FROM connections
WHERE connections.id = editors.connection_id
  AND length(ifnull(namespace ->> 0, '')) <= 255
  AND length(ifnull(namespace ->> 1, '')) <= 255;

ALTER TABLE editors DROP COLUMN namespace;
