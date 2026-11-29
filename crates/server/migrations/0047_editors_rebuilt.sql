-- Rebuilds the table of the editors to forbid a name that is empty or made of
-- blanks only (space, tab, line feed, vertical tab, form feed, carriage
-- return), and to order its columns by role: identity, place among the tabs,
-- connection, then content, display and dates. SQLite adds a CHECK only by
-- rebuilding the table. Foreign keys are off during the migrations: the
-- result tabs keep pointing at the table by its name.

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
    -- Last current database of the query session (`USE`, or the one it
    -- opened on), saved by the session as it changes (src/recorder.rs).
    -- Empty string: the database of the connection. Emptied when the editor
    -- changes connection, and when the database no longer opens.
    database_name TEXT NOT NULL DEFAULT '',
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

INSERT INTO editors_new (id, user_id, position, connection_id, database_name, name, sql, display, closed_at, created_at, updated_at)
SELECT id, user_id, position, connection_id, database_name, name, sql, display, closed_at, created_at, updated_at
FROM editors;

DROP TABLE editors;
ALTER TABLE editors_new RENAME TO editors;

CREATE INDEX editors_user ON editors (user_id, closed_at);
