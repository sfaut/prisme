-- Adds the engine PostgreSQL and its flavor (Engine and Flavor,
-- crates/connectors/src/api.rs and flavor.rs): its connections are servers
-- (connection_servers), as those of MySQL and MariaDB.
INSERT INTO engines (key, family) VALUES ('postgresql', 'server');
INSERT INTO flavors (key, engine) VALUES ('postgresql', 'postgresql');
