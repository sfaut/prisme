-- Names the database of a connection held in files by its alias in the
-- sessions (`schema_name` becomes `alias`): a schema in SQLite, a catalog in
-- DuckDB. The rules of the names (main one first, reserved names, case) are
-- those of the engine (FilesRules), checked by the server
-- (src/connections.rs): the CHECK on `main` and `temp` leaves the table.
-- SQLite cannot change a CHECK constraint: the table is rebuilt, with its
-- rows.

-- Databases of the connections held in files (family 'files'), one row per
-- database: the main one at position 0, then the databases attached to it,
-- in their order of attachment.
CREATE TABLE connection_files_new (
    -- Connection the database belongs to.
    connection_id INTEGER NOT NULL REFERENCES connections (id) ON DELETE CASCADE,
    -- Rank of the database in the connection: 0 for the main one, then the
    -- order of attachment.
    position INTEGER NOT NULL CHECK (position >= 0),
    -- Name of the database in the sessions (`main` for the main one in
    -- SQLite, then the name of the `ATTACH … AS alias`), unique in the
    -- connection.
    alias TEXT NOT NULL CHECK (length(alias) BETWEEN 1 AND 64),
    -- Protocol of the location.
    scheme TEXT NOT NULL REFERENCES schemes (key),
    -- Location of the database in its protocol: absolute path for 'file',
    -- URL for 'http' and 'https', empty string for 'memory'.
    location TEXT NOT NULL DEFAULT '' CHECK (length(location) <= 2048 AND (location = '') = (scheme = 'memory')),
    PRIMARY KEY (connection_id, position),
    UNIQUE (connection_id, alias)
) STRICT, WITHOUT ROWID;

INSERT INTO connection_files_new (connection_id, position, alias, scheme, location)
SELECT connection_id, position, schema_name, scheme, location
FROM connection_files;

DROP TABLE connection_files;
ALTER TABLE connection_files_new RENAME TO connection_files;
