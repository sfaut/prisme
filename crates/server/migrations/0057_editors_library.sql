-- Library of the editors: an editor saved by its user (name, description,
-- badges, folder) is kept when closed; a draft, never saved, is purged after
-- the retention of the closed editors (src/library.rs).

-- Folders of the library of each user, in a tree without depth limit.
CREATE TABLE editor_folders (
    -- Id of the folder.
    id INTEGER PRIMARY KEY,
    -- Owner of the folder.
    user_id INTEGER NOT NULL REFERENCES users (id) ON DELETE CASCADE,
    -- Folder holding this one; NULL at the root of the library ("Mes
    -- éditeurs"). Only an empty folder is deleted (src/library.rs).
    parent_id INTEGER REFERENCES editor_folders (id) ON DELETE CASCADE,
    -- Name of the folder: never empty, nor blanks only.
    name TEXT NOT NULL CHECK (
        length(name) <= 100 AND trim(name, ' ' || char(9, 10, 11, 12, 13)) <> ''
    ),
    -- Date of creation, in UTC, ISO 8601.
    created_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now'))
) STRICT;

-- Two folders of the same place have different names, case ignored.
CREATE UNIQUE INDEX editor_folders_name ON editor_folders (user_id, ifnull(parent_id, 0), lower(name));

-- Badges of each user, given to saved editors to sort them across folders.
-- A badge no editor carries any more is deleted (src/library.rs).
CREATE TABLE editor_badges (
    -- Id of the badge.
    id INTEGER PRIMARY KEY,
    -- Owner of the badge.
    user_id INTEGER NOT NULL REFERENCES users (id) ON DELETE CASCADE,
    -- Name of the badge, unique per user, case ignored.
    name TEXT NOT NULL COLLATE NOCASE CHECK (
        length(name) <= 50 AND trim(name, ' ' || char(9, 10, 11, 12, 13)) <> ''
    ),
    -- Hue of the badge, from the palette of the theme (`BadgeHue`), given in
    -- turn as badges are created.
    hue TEXT NOT NULL CHECK (hue IN ('blue', 'violet', 'green', 'amber', 'red', 'teal', 'pink', 'cyan')),
    UNIQUE (user_id, name)
) STRICT;

-- Badges carried by each editor.
CREATE TABLE editor_badge_links (
    -- Editor carrying the badge.
    editor_id INTEGER NOT NULL REFERENCES editors (id) ON DELETE CASCADE,
    -- Badge carried.
    badge_id INTEGER NOT NULL REFERENCES editor_badges (id) ON DELETE CASCADE,
    PRIMARY KEY (editor_id, badge_id)
) STRICT, WITHOUT ROWID;

CREATE INDEX editor_badge_links_badge ON editor_badge_links (badge_id);

-- What the editor does, written by its user in its card: at most 300
-- characters, empty for none.
ALTER TABLE editors ADD COLUMN description TEXT NOT NULL DEFAULT '' CHECK (length(description) <= 300);
-- Folder of a saved editor in the library; NULL at the root, and for a draft.
ALTER TABLE editors ADD COLUMN folder_id INTEGER REFERENCES editor_folders (id) ON DELETE SET NULL;
-- Date of the first save, in UTC, ISO 8601; empty string for a draft, which
-- is purged after its closing.
ALTER TABLE editors ADD COLUMN saved_at TEXT NOT NULL DEFAULT '';

CREATE INDEX editors_folder ON editors (folder_id);
