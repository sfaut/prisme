//! Settings of the update, one set per user: whether Prisme checks for a
//! newer version, what it does with one, the version ignored and the last
//! one whose notes were shown (`docs/roadmaps/UPDATE.md`, decisions 2 and 8).
//!
//! They live in the columns `update_*` of `users`
//! (`migrations/internal/0068_users_updates.sql`), read and saved whole as the
//! settings of the preferences. Synchronous functions (`rusqlite`), called
//! from blocking tasks.

use rusqlite::{Connection, params};
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use super::version::Version;

/// Errors reading or saving the settings of the update.
#[derive(Debug, thiserror::Error)]
pub(crate) enum UpdateSettingsError {
    /// Error of the internal database.
    #[error("internal database: {0}")]
    Sqlite(#[from] rusqlite::Error),

    /// A version that is neither empty nor `X.Y.Z`.
    #[error("update: \"{0}\" is no version")]
    InvalidVersion(String),
}

/// What Prisme does with a newer version.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "lowercase")]
#[ts(export)]
pub(crate) enum InstallMode {
    /// Tells that a version exists, nothing more.
    Warn,
    /// Downloads it and offers the installation.
    #[default]
    Offer,
    /// Downloads it and installs it when no work is running.
    Auto,
}

impl InstallMode {
    /// Value in the database.
    fn as_str(self) -> &'static str {
        match self {
            Self::Warn => "warn",
            Self::Offer => "offer",
            Self::Auto => "auto",
        }
    }

    /// Mode of a value of the database; the default for an unknown one.
    fn parse(value: &str) -> Self {
        match value {
            "warn" => Self::Warn,
            "auto" => Self::Auto,
            _ => Self::Offer,
        }
    }
}

/// Settings of the update of a user.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub(crate) struct UpdateSettings {
    /// Does Prisme check for a newer version by itself? On by default.
    pub check: bool,
    /// What it does with a newer version.
    pub mode: InstallMode,
    /// Version ignored (`0.21.0`), empty for none.
    pub ignored_version: String,
    /// Last version whose release notes were shown (`0.21.0`), empty for none.
    pub seen_version: String,
}

impl Default for UpdateSettings {
    /// The settings of a user who changed nothing.
    fn default() -> Self {
        Self {
            check: true,
            mode: InstallMode::default(),
            ignored_version: String::new(),
            seen_version: String::new(),
        }
    }
}

/// Settings of the update of the user `user_id`.
pub(crate) fn load(db: &Connection, user_id: i64) -> Result<UpdateSettings, UpdateSettingsError> {
    Ok(db.query_row(
        "SELECT update_check, update_mode, update_ignored_version, update_seen_version \
         FROM users WHERE id = ?1",
        params![user_id],
        |row| {
            Ok(UpdateSettings {
                check: row.get(0)?,
                mode: InstallMode::parse(&row.get::<_, String>(1)?),
                ignored_version: row.get(2)?,
                seen_version: row.get(3)?,
            })
        },
    )?)
}

/// Saves the settings of the update of the user `user_id`, after checking
/// the versions.
pub(crate) fn update(
    db: &Connection,
    user_id: i64,
    settings: &UpdateSettings,
) -> Result<(), UpdateSettingsError> {
    for version in [&settings.ignored_version, &settings.seen_version] {
        if !version.is_empty() && Version::parse(version).is_none() {
            return Err(UpdateSettingsError::InvalidVersion(version.clone()));
        }
    }
    db.execute(
        "UPDATE users SET update_check = ?2, update_mode = ?3, \
         update_ignored_version = ?4, update_seen_version = ?5 WHERE id = ?1",
        params![
            user_id,
            settings.check,
            settings.mode.as_str(),
            settings.ignored_version,
            settings.seen_version
        ],
    )?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::store;

    #[test]
    fn gives_the_defaults_until_the_user_saves_something() {
        let db = store::open_in_memory();
        let user = store::ensure_user(&db, "owner@example.com").unwrap();
        let settings = load(&db, user).unwrap();
        assert_eq!(settings, UpdateSettings::default());
        assert!(settings.check && settings.mode == InstallMode::Offer);
    }

    #[test]
    fn saves_the_settings_of_a_user_alone() {
        let db = store::open_in_memory();
        let user = store::ensure_user(&db, "owner@example.com").unwrap();
        let other = store::ensure_user(&db, "other@example.com").unwrap();
        let settings = UpdateSettings {
            check: false,
            mode: InstallMode::Auto,
            ignored_version: "0.21.0".to_string(),
            seen_version: "0.20.0".to_string(),
        };
        update(&db, user, &settings).unwrap();
        assert_eq!(load(&db, user).unwrap(), settings);
        assert_eq!(load(&db, other).unwrap(), UpdateSettings::default());
    }

    #[test]
    fn refuses_a_version_that_is_no_version() {
        let db = store::open_in_memory();
        let user = store::ensure_user(&db, "owner@example.com").unwrap();
        for refused in ["latest", "0.21", "0.21.0-rc.1"] {
            let settings = UpdateSettings {
                ignored_version: refused.to_string(),
                ..UpdateSettings::default()
            };
            assert!(matches!(
                update(&db, user, &settings),
                Err(UpdateSettingsError::InvalidVersion(_))
            ));
        }
    }

    #[test]
    fn refuses_a_mode_that_is_unknown_to_the_database() {
        let db = store::open_in_memory();
        let user = store::ensure_user(&db, "owner@example.com").unwrap();
        assert!(
            db.execute(
                "UPDATE users SET update_mode = 'sometimes' WHERE id = ?1",
                params![user]
            )
            .is_err()
        );
    }
}
