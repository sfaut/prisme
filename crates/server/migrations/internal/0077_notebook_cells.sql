-- Cells of the notebooks (docs/roadmaps/NOTEBOOK.md, decisions 2 and 13).
CREATE TABLE notebook_cells (
    -- The default name of a cell holds its number: never given again.
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    notebook_id INTEGER NOT NULL REFERENCES notebooks (id) ON DELETE CASCADE ON UPDATE CASCADE,
    -- Rank in the notebook, from 0.
    position INTEGER NOT NULL DEFAULT 0,
    -- What the text is (`CellKind`, src/notebooks/cells.rs).
    kind TEXT NOT NULL CHECK (kind IN ('sql', 'markdown', 'html')),
    -- Name by which the SQL of the other cells reads the result of this one.
    name TEXT NOT NULL CHECK (length(name) BETWEEN 1 AND 100),
    text TEXT NOT NULL DEFAULT '',
    -- Display as JSON (`CellDisplay`, src/notebooks/display.rs). Empty string
    -- as long as none is saved.
    display TEXT NOT NULL DEFAULT '',
    created_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now')),
    text_changed_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now'))
) STRICT;

-- The case is ignored for ASCII letters only here, as DuckDB does for the
-- names of its tables; the code ignores it for every letter.
CREATE UNIQUE INDEX notebook_cells_name ON notebook_cells (notebook_id, name COLLATE NOCASE);

-- What a SQL cell has of its own: where its text runs.
CREATE TABLE notebook_sql_cells (
    id INTEGER PRIMARY KEY REFERENCES notebook_cells (id) ON DELETE CASCADE ON UPDATE CASCADE,
    -- A connection, or the results of the notebook. In a column of its own: a
    -- cell without a connection is not a cell of the notebook.
    source TEXT NOT NULL CHECK (source IN ('connection', 'notebook')),
    -- NULL as long as none is chosen, and for a cell of the notebook. A
    -- connection that a cell uses is not deleted.
    connection_id INTEGER REFERENCES connections (id) ON DELETE NO ACTION ON UPDATE CASCADE,
    -- Database and schema the text runs on. Empty string: those of the
    -- connection, or the engine lacks this level.
    database_name TEXT NOT NULL DEFAULT '' CHECK (length(database_name) <= 255),
    schema_name TEXT NOT NULL DEFAULT '' CHECK (length(schema_name) <= 255),
    CHECK (source = 'connection'
           OR (connection_id IS NULL AND database_name = '' AND schema_name = ''))
) STRICT;

CREATE INDEX notebook_sql_cells_connection ON notebook_sql_cells (connection_id);

-- Display of a notebook as JSON (`NotebookDisplay`, src/notebooks/display.rs):
-- width of its column, panels, active cell. Empty string as long as none is
-- saved.
ALTER TABLE notebooks ADD COLUMN display TEXT NOT NULL DEFAULT '';
