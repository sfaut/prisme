-- File of a notebook (docs/roadmaps/NOTEBOOK.md, decisions 10, 11 and 40).

-- What Prisme keeps for itself: no cell writes there.
CREATE SCHEMA prisme;

-- Version of this file, in one row.
CREATE TABLE prisme.schema_version (
    -- Number of the last migration applied.
    version INTEGER NOT NULL
);
COMMENT ON TABLE prisme.schema_version IS 'Version of the file, in one row';
COMMENT ON COLUMN prisme.schema_version.version IS 'Number of the last migration applied';
INSERT INTO prisme.schema_version VALUES (0);

-- Results of the cells, one table per cell, under its name.
CREATE SCHEMA results;

-- Run each table of the schema results comes from.
CREATE TABLE prisme.result_tables (
    -- Run of prisme.db (notebook_runs.id).
    run_id BIGINT NOT NULL,
    -- Table of the schema results.
    table_name VARCHAR NOT NULL
);
COMMENT ON TABLE prisme.result_tables IS 'Run each table of the schema results comes from';
COMMENT ON COLUMN prisme.result_tables.run_id IS 'Run, a row of notebook_runs in prisme.db';
COMMENT ON COLUMN prisme.result_tables.table_name IS 'Table of the schema results: the name of a cell, followed by " (partial)" while a run fills it';
