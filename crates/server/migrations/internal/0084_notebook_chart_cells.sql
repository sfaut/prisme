-- Chart cells of the notebooks (docs/roadmaps/ABSCISSE.md, step 14): their
-- text is the name of the cell whose result they draw. SQLite does not change
-- a constraint: the table is written again.
CREATE TABLE notebook_cells_new (
    -- The default name of a cell holds its number: never given again.
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    notebook_id INTEGER NOT NULL REFERENCES notebooks (id) ON DELETE CASCADE ON UPDATE CASCADE,
    -- Rank in the notebook, from 0.
    position INTEGER NOT NULL DEFAULT 0,
    -- What the text is (`CellKind`, src/notebooks/cells.rs).
    kind TEXT NOT NULL CHECK (kind IN ('sql', 'markdown', 'html', 'chart')),
    -- Name by which the SQL of the other cells reads the result of this one.
    name TEXT NOT NULL CHECK (length(name) BETWEEN 1 AND 100),
    -- For a chart, the name of the cell it draws; empty as long as none is
    -- chosen.
    text TEXT NOT NULL DEFAULT '',
    -- Display as JSON (`CellDisplay`, src/notebooks/display.rs). Empty string
    -- as long as none is saved.
    display TEXT NOT NULL DEFAULT '',
    created_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now')),
    text_changed_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now'))
) STRICT;

INSERT INTO notebook_cells_new
    (id, notebook_id, position, kind, name, text, display, created_at, text_changed_at)
SELECT id, notebook_id, position, kind, name, text, display, created_at, text_changed_at
FROM notebook_cells;

-- The numbers of the cells deleted since are not given again either. A table
-- never written has no row in `sqlite_sequence`.
DELETE FROM sqlite_sequence WHERE name = 'notebook_cells_new';
INSERT INTO sqlite_sequence (name, seq)
SELECT 'notebook_cells_new', seq FROM sqlite_sequence WHERE name = 'notebook_cells';

DROP TABLE notebook_cells;
ALTER TABLE notebook_cells_new RENAME TO notebook_cells;

CREATE UNIQUE INDEX notebook_cells_name ON notebook_cells (notebook_id, name COLLATE NOCASE);
