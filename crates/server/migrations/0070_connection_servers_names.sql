-- Longer names of account and of database in the connections to a server
-- (docs/roadmaps/CLICKHOUSE.md, decision 33): ClickHouse takes databases of
-- more than 200 characters, and accounts of any length. SQLite changes no
-- CHECK in place: the table is rebuilt, with the foreign keys off
-- (src/store.rs) as for 0037; no other table refers to it.
CREATE TABLE connection_servers_new (
    -- Connection these settings belong to.
    connection_id INTEGER PRIMARY KEY REFERENCES connections (id) ON DELETE CASCADE,
    -- Host name or IP address of the server.
    host TEXT NOT NULL CHECK (length(host) BETWEEN 1 AND 253),
    -- TCP port of the server.
    port INTEGER NOT NULL CHECK (port BETWEEN 1 AND 65535),
    -- Connection account, at the length of an e-mail address (254), which
    -- some directories give as the name of an account, or a little more.
    username TEXT NOT NULL CHECK (length(username) BETWEEN 1 AND 255),
    -- Password of the account, encrypted with the master key.
    password_secret BLOB NOT NULL,
    -- Database selected on connection; empty string: none. At the length of
    -- the name of a file, which ClickHouse makes of it.
    database_name TEXT NOT NULL DEFAULT '' CHECK (length(database_name) <= 255),
    -- How the connections use TLS (TlsMode, crates/connectors/src/tls.rs):
    -- see 0061.
    tls_mode TEXT NOT NULL DEFAULT 'prefer'
        CHECK (tls_mode IN ('disable', 'prefer', 'require', 'verify_ca', 'verify_full')),
    -- Certificates of the authorities that check the server, as PEM text;
    -- empty string: those known to Prisme.
    tls_authority TEXT NOT NULL DEFAULT '' CHECK (length(tls_authority) <= 65536)
) STRICT;

INSERT INTO connection_servers_new (connection_id, host, port, username, password_secret, database_name, tls_mode, tls_authority)
SELECT connection_id, host, port, username, password_secret, database_name, tls_mode, tls_authority
FROM connection_servers;

DROP TABLE connection_servers;
ALTER TABLE connection_servers_new RENAME TO connection_servers;
