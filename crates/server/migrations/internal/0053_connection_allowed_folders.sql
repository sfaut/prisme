-- Allowed folders of the connections held in files (docs/roadmaps/DUCKDB.md,
-- decisions 2 and 43): the folders the statements of DuckDB reach, besides
-- the files of the databases of the connection, set when its instance opens.

-- Do the statements reach only the allowed folders and the files of the
-- databases (switch "Dossiers autorisés")? 1: yes (default), 0: every file
-- Prisme reaches. Read by DuckDB only.
ALTER TABLE connection_file_options
    ADD COLUMN allowed_folders_only INTEGER NOT NULL DEFAULT 1 CHECK (allowed_folders_only IN (0, 1));

-- Allowed folders of a connection held in files, one row per folder, in
-- the order the user gave them.
CREATE TABLE connection_allowed_folders (
    -- Connection the folder belongs to.
    connection_id INTEGER NOT NULL REFERENCES connections (id) ON DELETE CASCADE,
    -- Rank of the folder in the connection, from 0.
    position INTEGER NOT NULL CHECK (position >= 0),
    -- Absolute path of the folder, unique in the connection.
    path TEXT NOT NULL CHECK (length(path) BETWEEN 1 AND 2048),
    PRIMARY KEY (connection_id, position),
    UNIQUE (connection_id, path)
) STRICT, WITHOUT ROWID;
