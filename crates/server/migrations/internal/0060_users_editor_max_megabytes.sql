-- Largest text of an SQL editor that is saved, now in megabytes (10^6 bytes)
-- of UTF-8, as the interface counts sizes in units of the SI.
ALTER TABLE users RENAME COLUMN editor_max_mebibytes TO editor_max_megabytes;
