-- Read-only account of the PostgreSQL development servers (`compose.yaml`),
-- created on their first start: `reader`, without a password (the servers
-- trust the connections of the machine), reads every table of the demo
-- database and writes nothing. The role `pg_read_all_data` comes in 14
-- (https://www.postgresql.org/docs/14/predefined-roles.html): before, the
-- rights are given by schema, for the tables there and those to come.

CREATE ROLE reader LOGIN;
\connect warehouse
DO $$
DECLARE
  schema_name text;
BEGIN
  IF current_setting('server_version_num')::int >= 140000 THEN
    EXECUTE 'GRANT pg_read_all_data TO reader';
  ELSE
    FOREACH schema_name IN ARRAY ARRAY['inventory', 'sales'] LOOP
      EXECUTE format('GRANT USAGE ON SCHEMA %I TO reader', schema_name);
      EXECUTE format('GRANT SELECT ON ALL TABLES IN SCHEMA %I TO reader', schema_name);
      EXECUTE format('ALTER DEFAULT PRIVILEGES IN SCHEMA %I GRANT SELECT ON TABLES TO reader', schema_name);
    END LOOP;
  END IF;
END
$$;
