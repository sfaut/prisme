-- ClickHouse joins the engines (docs/roadmaps/CLICKHOUSE.md, step 3): one
-- flavor of its own, its connections in the family of the servers.
INSERT INTO engines (key, family) VALUES ('clickhouse', 'server');
INSERT INTO flavors (key, engine) VALUES ('clickhouse', 'clickhouse');
