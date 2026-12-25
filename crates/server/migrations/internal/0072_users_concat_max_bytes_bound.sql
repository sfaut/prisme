-- Longest text of a GROUP_CONCAT of the Pivoteur, in bytes of UTF-8: up to
-- 1 MB (10^6 bytes), as every size of the interface, where the bound was
-- 1 MiB. SQLite cannot change the CHECK of a column: a new one takes the
-- values, those above the bound brought down to it, then the name.
ALTER TABLE users ADD COLUMN concat_max_bytes_bounded INTEGER NOT NULL DEFAULT 1000 CHECK (concat_max_bytes_bounded BETWEEN 100 AND 1000000);

UPDATE users SET concat_max_bytes_bounded = min(1000000, concat_max_bytes);

ALTER TABLE users DROP COLUMN concat_max_bytes;

ALTER TABLE users RENAME COLUMN concat_max_bytes_bounded TO concat_max_bytes;
