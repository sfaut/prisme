-- What a run started from, by which its result is known to be out of date
-- (docs/roadmaps/NOTEBOOK.md, decisions 2 and 26).

-- Database and schema that the cell chose; those of the session, in
-- database_name and schema_name, follow its statements. Empty string: those of
-- the connection, or a level that the engine lacks.
ALTER TABLE notebook_runs ADD COLUMN chosen_database TEXT NOT NULL DEFAULT ''
    CHECK (length(chosen_database) <= 255);
ALTER TABLE notebook_runs ADD COLUMN chosen_schema TEXT NOT NULL DEFAULT ''
    CHECK (length(chosen_schema) <= 255);

-- Results that a run on the notebook read: a cell read that ran again since
-- leaves the run out of date.
CREATE TABLE notebook_run_reads (
    run_id INTEGER NOT NULL REFERENCES notebook_runs (id) ON DELETE CASCADE ON UPDATE CASCADE,
    -- Cell read, by its name in the text of the run.
    cell_id INTEGER NOT NULL REFERENCES notebook_cells (id) ON DELETE CASCADE ON UPDATE CASCADE,
    -- Run of this cell whose result was read. No foreign key: the next success
    -- of the cell deletes it, and its number, never given again, then differs
    -- from that of the present result.
    read_run_id INTEGER NOT NULL,
    PRIMARY KEY (run_id, cell_id)
) STRICT, WITHOUT ROWID;

CREATE INDEX notebook_run_reads_cell ON notebook_run_reads (cell_id);
