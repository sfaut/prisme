-- Delay between the last change of the text of an SQL editor and its save,
-- in milliseconds, set in the settings.
ALTER TABLE users ADD COLUMN editor_save_ms INTEGER NOT NULL DEFAULT 1000 CHECK (editor_save_ms BETWEEN 100 AND 10000);
