-- Saves the current namespace of an editor as a path of several levels (a
-- catalog then a schema in DuckDB), in place of the name of a database:
-- `database_name` becomes `namespace`, a JSON array of names, from the
-- outermost level to the innermost one (`["shop"]`, `["ventes", "public"]`),
-- `[]` for none. SQLite adds a CHECK only by rebuilding the table. Foreign
-- keys are off during the migrations: the result tabs keep pointing at the
-- table by its name.

-- SQL editors opened by each user (tabs at the top of the screen), with
-- their text, their connection and their display: everything survives a page
-- reload or the browser being closed. Result tabs are in result_tabs.
CREATE TABLE editors_new (
    -- Id of the editor.
    id INTEGER PRIMARY KEY,
    -- Owner of the editor.
    user_id INTEGER NOT NULL REFERENCES users (id) ON DELETE CASCADE,
    -- Rank of the tab among the open editors of the user.
    position INTEGER NOT NULL DEFAULT 0,
    -- Connection of the editor; NULL as long as none is chosen, and when the
    -- connection is deleted.
    connection_id INTEGER REFERENCES connections (id) ON DELETE SET NULL,
    -- Last current namespace of the query session (`USE`, or the one it
    -- opened on), saved by the session as it changes (src/recorder.rs): a
    -- JSON array of names, from the outermost level to the innermost one.
    -- Empty array: the namespace of the connection. Emptied when the editor
    -- changes connection, and when one of its databases no longer opens.
    namespace TEXT NOT NULL DEFAULT '[]' CHECK (
        length(namespace) <= 1000 AND json_valid(namespace) AND json_type(namespace) = 'array'
    ),
    -- Name of the tab: never empty, nor blanks only; by default the name of
    -- the connection (src/editors.rs).
    name TEXT NOT NULL CHECK (
        length(name) <= 100 AND trim(name, ' ' || char(9, 10, 11, 12, 13)) <> ''
    ),
    -- Text of the editor.
    sql TEXT NOT NULL DEFAULT '',
    -- Display as JSON (`EditorDisplay`, src/editor_display.rs): panels, tree
    -- of the object navigator. Empty string as long as none is saved.
    display TEXT NOT NULL DEFAULT '',
    -- Closing date in UTC, ISO 8601; empty string for an open editor. A
    -- closed editor stays reopenable until its purge (src/editors.rs).
    closed_at TEXT NOT NULL DEFAULT '',
    -- Date of creation, in UTC, ISO 8601.
    created_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now')),
    -- Date of the last change, in UTC, ISO 8601.
    updated_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now'))
) STRICT;

INSERT INTO editors_new (id, user_id, position, connection_id, namespace, name, sql, display, closed_at, created_at, updated_at)
SELECT id, user_id, position, connection_id,
       CASE WHEN database_name = '' THEN '[]' ELSE json_array(database_name) END,
       name, sql, display, closed_at, created_at, updated_at
FROM editors;

DROP TABLE editors;
ALTER TABLE editors_new RENAME TO editors;

CREATE INDEX editors_user ON editors (user_id, closed_at);
