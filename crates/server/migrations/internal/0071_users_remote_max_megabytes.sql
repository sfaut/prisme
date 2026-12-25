-- Largest remote file downloaded, now in megabytes (10^6 bytes), as every size
-- of the interface. SQLite cannot change the CHECK of a column: a new one takes
-- the values. The former default (1024 MiB) becomes the new one (1000 MB); a
-- value chosen by the user is converted, rounded up so that no file allowed
-- before is refused, within the new bound (100 GB).
ALTER TABLE users ADD COLUMN remote_max_megabytes INTEGER NOT NULL DEFAULT 1000 CHECK (remote_max_megabytes BETWEEN 1 AND 100000);

UPDATE users
SET remote_max_megabytes = min(100000, (remote_max_mebibytes * 1048576 + 999999) / 1000000)
WHERE remote_max_mebibytes <> 1024;

ALTER TABLE users DROP COLUMN remote_max_mebibytes;
