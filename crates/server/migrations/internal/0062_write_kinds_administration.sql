-- Adds the switches of what no switch allowed, for every engine (WriteKind,
-- crates/dialects/src/classify.rs; docs/roadmaps/POSTGRESQL.md, decision 22):
-- the triggers (and the event triggers and rules of PostgreSQL), the roles
-- and their privileges, the servers (and the foreign data wrappers and user
-- mappings of PostgreSQL), the replication, the tablespaces, and the
-- settings of the server (ALTER SYSTEM).
INSERT INTO write_kinds (key) VALUES
    ('create_trigger'), ('alter_trigger'), ('drop_trigger'),
    ('create_role'), ('alter_role'), ('grant'), ('drop_role'),
    ('create_server'), ('alter_server'), ('drop_server'),
    ('create_replication'), ('alter_replication'), ('drop_replication'),
    ('create_tablespace'), ('alter_tablespace'), ('drop_tablespace'),
    ('server_settings');
