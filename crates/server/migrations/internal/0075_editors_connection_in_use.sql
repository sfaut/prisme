-- A connection in use is not deleted (docs/roadmaps/NOTEBOOK.md, decision 5):
-- the editors lost theirs without a word. SQLite changes a foreign key only by
-- rebuilding the table. Foreign keys are off during the migrations: the result
-- tabs keep pointing at the table by its name.

-- SQL editors: what a document of this kind has of its own. Result tabs are
-- in result_tabs.
CREATE TABLE editors_new (
    -- Document of the editor.
    id INTEGER PRIMARY KEY REFERENCES documents (id) ON DELETE CASCADE ON UPDATE CASCADE,
    -- Connection of the editor; NULL as long as none is chosen. A connection
    -- that an editor uses is not deleted.
    connection_id INTEGER REFERENCES connections (id) ON DELETE NO ACTION ON UPDATE CASCADE,
    -- Last current database of the query session (a catalog in DuckDB), saved
    -- by the session as it changes (src/recorder.rs). Empty string: none, or
    -- the engine lacks this level. Emptied with `schema_name` when the editor
    -- changes connection, and when one of the two no longer opens.
    database_name TEXT NOT NULL DEFAULT '' CHECK (length(database_name) <= 255),
    -- Last current schema of the query session. Empty string: none, or the
    -- engine lacks this level.
    schema_name TEXT NOT NULL DEFAULT '' CHECK (length(schema_name) <= 255),
    -- Text of the editor.
    sql TEXT NOT NULL DEFAULT '',
    -- Display as JSON (`EditorDisplay`, src/editor_display.rs): panels, tree
    -- of the object navigator. Empty string as long as none is saved.
    display TEXT NOT NULL DEFAULT ''
) STRICT;

INSERT INTO editors_new (id, connection_id, database_name, schema_name, sql, display)
SELECT id, connection_id, database_name, schema_name, sql, display FROM editors;

DROP TABLE editors;
ALTER TABLE editors_new RENAME TO editors;

CREATE INDEX editors_connection ON editors (connection_id);
