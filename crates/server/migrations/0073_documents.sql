-- Documents (docs/roadmaps/NOTEBOOK.md, decision 1): what the editors and the
-- notebooks have in common leaves `editors` for a table of its own, linked by
-- the same id. The folders and the badges of the library become those of the
-- documents. SQLite changes a primary key and a foreign key only by rebuilding
-- the table. Foreign keys are off during the migrations: the result tabs keep
-- pointing at `editors` by its name.

-- Folders of the library of each user, in a tree without depth limit.
CREATE TABLE document_folders (
    -- Id of the folder.
    id INTEGER PRIMARY KEY,
    -- Owner of the folder.
    user_id INTEGER NOT NULL REFERENCES users (id) ON DELETE CASCADE ON UPDATE CASCADE,
    -- Folder holding this one; NULL at the root of the library. A folder that
    -- holds another one is not deleted.
    parent_id INTEGER REFERENCES document_folders (id) ON DELETE NO ACTION ON UPDATE CASCADE,
    -- Name of the folder: never empty, nor blanks only.
    name TEXT NOT NULL CHECK (
        length(name) <= 100 AND trim(name, ' ' || char(9, 10, 11, 12, 13)) <> ''
    ),
    -- Date of creation, in UTC, ISO 8601.
    created_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now'))
) STRICT;

INSERT INTO document_folders (id, user_id, parent_id, name, created_at)
SELECT id, user_id, parent_id, name, created_at FROM editor_folders;

-- Documents of each user: the SQL editors, then the notebooks. A row of the
-- table of its kind (`editors`) has the same id.
CREATE TABLE documents (
    -- Id of the document, never given again after a deletion.
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    -- Owner of the document.
    user_id INTEGER NOT NULL REFERENCES users (id) ON DELETE CASCADE ON UPDATE CASCADE,
    -- Folder of a saved document in the library; NULL at the root, and for a
    -- draft. A folder that holds a document is not deleted.
    folder_id INTEGER REFERENCES document_folders (id) ON DELETE NO ACTION ON UPDATE CASCADE,
    -- Rank of the tab among the open documents of the user.
    position INTEGER NOT NULL DEFAULT 0,
    -- Name of the document: never empty, nor blanks only.
    name TEXT NOT NULL CHECK (
        length(name) <= 100 AND trim(name, ' ' || char(9, 10, 11, 12, 13)) <> ''
    ),
    -- What the document does, written by its user in its card; empty for none.
    description TEXT NOT NULL DEFAULT '' CHECK (length(description) <= 300),
    -- Date of the first save in the library, in UTC, ISO 8601; empty string
    -- for a draft, which is purged after its closing (src/editors.rs).
    saved_at TEXT NOT NULL DEFAULT '',
    -- Closing date in UTC, ISO 8601; empty string for an open document.
    closed_at TEXT NOT NULL DEFAULT '',
    -- Date of creation, in UTC, ISO 8601.
    created_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now')),
    -- Date of the last change, in UTC, ISO 8601.
    updated_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now'))
) STRICT;

INSERT INTO documents (id, user_id, folder_id, position, name, description, saved_at, closed_at, created_at, updated_at)
SELECT id, user_id, folder_id, position, name, description, saved_at, closed_at, created_at, updated_at
FROM editors ORDER BY id;

-- SQL editors: what a document of this kind has of its own. Result tabs are
-- in result_tabs.
CREATE TABLE editors_new (
    -- Document of the editor.
    id INTEGER PRIMARY KEY REFERENCES documents (id) ON DELETE CASCADE ON UPDATE CASCADE,
    -- Connection of the editor; NULL as long as none is chosen, and when the
    -- connection is deleted.
    connection_id INTEGER REFERENCES connections (id) ON DELETE SET NULL ON UPDATE CASCADE,
    -- Last current namespace of the query session (`USE`, or the one it
    -- opened on), saved by the session as it changes (src/recorder.rs): a
    -- JSON array of names, from the outermost level to the innermost one.
    -- Empty array: the namespace of the connection. Emptied when the editor
    -- changes connection, and when one of its databases no longer opens.
    namespace TEXT NOT NULL DEFAULT '[]' CHECK (
        length(namespace) <= 1000 AND json_valid(namespace) AND json_type(namespace) = 'array'
    ),
    -- Text of the editor.
    sql TEXT NOT NULL DEFAULT '',
    -- Display as JSON (`EditorDisplay`, src/editor_display.rs): panels, tree
    -- of the object navigator. Empty string as long as none is saved.
    display TEXT NOT NULL DEFAULT ''
) STRICT;

INSERT INTO editors_new (id, connection_id, namespace, sql, display)
SELECT id, connection_id, namespace, sql, display FROM editors;

-- Badges of each user, given to saved documents to sort them across folders.
-- A badge no document carries any more is deleted (src/library.rs).
CREATE TABLE document_badges (
    -- Id of the badge.
    id INTEGER PRIMARY KEY,
    -- Owner of the badge.
    user_id INTEGER NOT NULL REFERENCES users (id) ON DELETE CASCADE ON UPDATE CASCADE,
    -- Name of the badge, unique per user, case ignored.
    name TEXT NOT NULL COLLATE NOCASE CHECK (
        length(name) <= 50 AND trim(name, ' ' || char(9, 10, 11, 12, 13)) <> ''
    ),
    -- Hue of the badge, from the palette of the theme (`BadgeHue`), given in
    -- turn as badges are created.
    hue TEXT NOT NULL CHECK (hue IN ('blue', 'violet', 'green', 'amber', 'red', 'teal', 'pink', 'cyan')),
    UNIQUE (user_id, name)
) STRICT;

INSERT INTO document_badges (id, user_id, name, hue)
SELECT id, user_id, name, hue FROM editor_badges;

-- Badges carried by each document.
CREATE TABLE document_badge_links (
    -- Document carrying the badge.
    document_id INTEGER NOT NULL REFERENCES documents (id) ON DELETE CASCADE ON UPDATE CASCADE,
    -- Badge carried.
    badge_id INTEGER NOT NULL REFERENCES document_badges (id) ON DELETE CASCADE ON UPDATE CASCADE,
    PRIMARY KEY (document_id, badge_id)
) STRICT, WITHOUT ROWID;

INSERT INTO document_badge_links (document_id, badge_id)
SELECT editor_id, badge_id FROM editor_badge_links;

DROP TABLE editor_badge_links;
DROP TABLE editor_badges;
DROP TABLE editors;
DROP TABLE editor_folders;
ALTER TABLE editors_new RENAME TO editors;

-- Two folders of the same place have different names, case ignored.
CREATE UNIQUE INDEX document_folders_name ON document_folders (user_id, ifnull(parent_id, 0), lower(name));
CREATE INDEX document_folders_parent ON document_folders (parent_id);
CREATE INDEX documents_user ON documents (user_id, closed_at);
CREATE INDEX documents_folder ON documents (folder_id);
CREATE INDEX document_badge_links_badge ON document_badge_links (badge_id);
CREATE INDEX editors_connection ON editors (connection_id);
