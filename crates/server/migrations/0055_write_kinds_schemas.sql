-- Splits the switch of the schemas into one switch per verb, as for the
-- other objects (WriteKind, crates/dialects/src/classify.rs): CREATE, ALTER
-- and DROP of a schema, and of a database of MySQL and MariaDB. A user who
-- allowed the schemas keeps the three.
INSERT INTO write_kinds (key) VALUES ('create_schema'), ('alter_schema'), ('drop_schema');

INSERT INTO user_allowed_writes (user_id, kind)
SELECT user_id, verb.kind
FROM user_allowed_writes
CROSS JOIN (
    SELECT 'create_schema' AS kind UNION ALL SELECT 'alter_schema' UNION ALL SELECT 'drop_schema'
) AS verb
WHERE user_allowed_writes.kind = 'schemas';

DELETE FROM user_allowed_writes WHERE kind = 'schemas';
DELETE FROM write_kinds WHERE key = 'schemas';
