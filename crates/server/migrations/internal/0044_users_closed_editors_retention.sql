-- Days a closed editor stays reopenable before it is purged with its result
-- tabs (src/editors.rs), set in the preferences of the user: 1 by default.
ALTER TABLE users ADD COLUMN closed_editors_retention_days INTEGER NOT NULL DEFAULT 1 CHECK (closed_editors_retention_days BETWEEN 1 AND 3650);
