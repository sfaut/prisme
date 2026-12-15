-- Adds the switches of the server of MySQL and MariaDB (WriteKind,
-- crates/dialects/src/classify.rs): ending the queries and the sessions
-- (KILL), and stopping, restarting, cloning or locking the server for a
-- backup (SHUTDOWN, RESTART, ALTER INSTANCE, CLONE INSTANCE, BACKUP STAGE).
INSERT INTO write_kinds (key) VALUES ('sessions'), ('server_control');
