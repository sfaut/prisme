-- Runs of the cells of the notebooks (docs/roadmaps/NOTEBOOK.md, decisions 2,
-- 6 and 12). Of each cell, the last successful run and the last one attempted
-- are kept; their rows are in the file of the notebook, where a table tells the
-- run it comes from by its number: never given again.
CREATE TABLE notebook_runs (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    cell_id INTEGER NOT NULL REFERENCES notebook_cells (id) ON DELETE CASCADE ON UPDATE CASCADE,
    -- Text that ran: the one of the cell may have changed since.
    text TEXT NOT NULL,
    -- Where it ran: a connection, or the results of the notebook.
    source TEXT NOT NULL CHECK (source IN ('connection', 'notebook')),
    -- NULL for a run on the notebook, and once the connection is deleted: a
    -- past run does not hold it back.
    connection_id INTEGER REFERENCES connections (id) ON DELETE SET NULL ON UPDATE CASCADE,
    -- Engine that wrote the values: their texts follow it, even once the
    -- connection is deleted or changed.
    engine TEXT NOT NULL REFERENCES engines (key) ON UPDATE CASCADE,
    -- Database and schema of the session when the text ran. Empty string: the
    -- engine lacks this level, or none was current.
    database_name TEXT NOT NULL DEFAULT '' CHECK (length(database_name) <= 255),
    schema_name TEXT NOT NULL DEFAULT '' CHECK (length(schema_name) <= 255),
    started_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now')),
    -- Empty string while it runs.
    ended_at TEXT NOT NULL DEFAULT '',
    outcome TEXT NOT NULL DEFAULT 'running'
        CHECK (outcome IN ('running', 'success', 'error', 'stopped')),
    -- What went wrong, as JSON (`ErrorDetail`, src/error_detail.rs): the page
    -- writes it in the language of the user. Empty string without an error.
    error TEXT NOT NULL DEFAULT '',
    -- What the last statement did, as JSON (`RunReport`,
    -- src/notebooks/runs.rs), to show it. Empty string before its end.
    report TEXT NOT NULL DEFAULT '',
    row_count INTEGER NOT NULL DEFAULT 0 CHECK (row_count >= 0),
    -- Volume received, in bytes.
    received_bytes INTEGER NOT NULL DEFAULT 0 CHECK (received_bytes >= 0),
    -- Time of the server until the columns of the result, in microseconds.
    execution_us INTEGER NOT NULL DEFAULT 0 CHECK (execution_us >= 0),
    -- Time of the transfer of the rows, in microseconds.
    transfer_us INTEGER NOT NULL DEFAULT 0 CHECK (transfer_us >= 0)
) STRICT;

CREATE INDEX notebook_runs_cell ON notebook_runs (cell_id);
CREATE INDEX notebook_runs_connection ON notebook_runs (connection_id);

-- Columns of the result of a run; none for a run that returned no rows.
CREATE TABLE notebook_run_columns (
    run_id INTEGER NOT NULL REFERENCES notebook_runs (id) ON DELETE CASCADE ON UPDATE CASCADE,
    -- Rank in the result, from 0.
    position INTEGER NOT NULL CHECK (position >= 0),
    -- Name given by the server: possibly empty, or that of another column.
    name TEXT NOT NULL,
    -- Family of its type (`TypeFamily`, crates/connectors/src/columns.rs).
    type_family TEXT NOT NULL,
    -- Type, as the server names it: the values come back in its form.
    type_name TEXT NOT NULL,
    -- Column of a table it reads: its database, its table, its name. Empty
    -- strings for an expression.
    origin_schema TEXT NOT NULL DEFAULT '',
    origin_table TEXT NOT NULL DEFAULT '',
    origin_column TEXT NOT NULL DEFAULT '',
    -- 1 if this column belongs to the primary key of its table.
    origin_primary_key INTEGER NOT NULL DEFAULT 0 CHECK (origin_primary_key IN (0, 1)),
    PRIMARY KEY (run_id, position)
) STRICT, WITHOUT ROWID;
