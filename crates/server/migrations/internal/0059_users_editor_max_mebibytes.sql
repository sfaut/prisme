-- Largest text of an SQL editor that is saved, in mebibytes of UTF-8, set
-- in the settings (src/settings.rs, `EDITOR_MAX_MEBIBYTES`).
ALTER TABLE users ADD COLUMN editor_max_mebibytes INTEGER NOT NULL DEFAULT 10 CHECK (editor_max_mebibytes BETWEEN 1 AND 50);
