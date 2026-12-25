-- Time zone of the sessions and text of a timestamp with time zone, set in
-- the preferences of the user (src/settings.rs; docs/roadmaps/DUCKDB.md,
-- decision 41).

-- Time zone of the sessions of the engines that keep one per session
-- (DuckDB), an IANA name (Europe/Paris); empty string: that of the system
-- (default).
ALTER TABLE users ADD COLUMN time_zone TEXT NOT NULL DEFAULT '' CHECK (length(time_zone) <= 64);

-- How a timestamp with time zone is written in a result: 'session', in the
-- time zone of the session (default), or 'utc'.
ALTER TABLE users ADD COLUMN zoned_text TEXT NOT NULL DEFAULT 'session' CHECK (zoned_text IN ('session', 'utc'));
