-- Settings of the update of Prisme, set in the preferences of the user
-- (src/updater/settings.rs; docs/roadmaps/UPDATE.md, decisions 2 and 8).

-- Does Prisme check for a newer version, at its start then once a day?
-- 1 (default): yes; 0: no, only the button "check for updates" asks.
ALTER TABLE users ADD COLUMN update_check INTEGER NOT NULL DEFAULT 1 CHECK (update_check IN (0, 1));

-- What Prisme does with a newer version: warn (tell only), offer (download it
-- and offer the installation, default), auto (install it by itself).
ALTER TABLE users ADD COLUMN update_mode TEXT NOT NULL DEFAULT 'offer' CHECK (update_mode IN ('warn', 'offer', 'auto'));

-- Version the user chose to ignore (`0.21.0`): no warning until a newer one is
-- published. Empty string (default): none.
ALTER TABLE users ADD COLUMN update_ignored_version TEXT NOT NULL DEFAULT '' CHECK (length(update_ignored_version) <= 20);

-- Last version whose release notes the user was shown, after an update
-- (`0.21.0`). Empty string (default): none yet.
ALTER TABLE users ADD COLUMN update_seen_version TEXT NOT NULL DEFAULT '' CHECK (length(update_seen_version) <= 20);
