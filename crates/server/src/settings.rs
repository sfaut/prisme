//! Settings of the user: the default row limit, added to the queries that do
//! not write one (see `docs/roadmaps/V1.md`, section 2.3), the read-only mode of the
//! query sessions and the writes they allow (`docs/roadmaps/V1.md`, section 2.4), the
//! retention of the console's history and debug log, the retention of the
//! closed editors, the indentation of the SQL editor, the delay before the
//! save of the text of an SQL editor, the largest text of an SQL editor that
//! is saved, the longest text of a `GROUP_CONCAT` of the Pivoteur,
//! the shortest delay between two computations of the Pivoteur during the
//! reception of the rows, and the time zone of the sessions with the text of
//! a timestamp with time zone (`docs/roadmaps/DUCKDB.md`, decision 41), and the
//! language of the interface (`docs/roadmaps/I18N.md`, decision 3), and the
//! heights and the width of the notebooks (`docs/roadmaps/NOTEBOOK.md`,
//! decision 39), and those of the charts (`chart_settings.rs`).
//!
//! The settings are stored in the `users` table (see `migrations/internal/0003_users_row_limit.sql`,
//! `migrations/internal/0011_users_read_only_session.sql`,
//! `migrations/internal/0014_users_console_retention.sql`,
//! `migrations/internal/0016_users_indent_size.sql`,
//! `migrations/internal/0025_users_concat_max_bytes.sql` and
//! `migrations/internal/0026_users_pivot_refresh_ms.sql`,
//! `migrations/internal/0039_users_remote_locations.sql`,
//! `migrations/internal/0044_users_closed_editors_retention.sql`,
//! `migrations/internal/0054_users_time_zone.sql`,
//! `migrations/internal/0056_users_editor_save_ms.sql`,
//! `migrations/internal/0059_users_editor_max_mebibytes.sql`, renamed by
//! `migrations/internal/0060_users_editor_max_megabytes.sql`,
//! `migrations/internal/0067_users_language.sql`,
//! `migrations/internal/0071_users_remote_max_megabytes.sql`,
//! `migrations/internal/0072_users_concat_max_bytes_bound.sql` and
//! `migrations/internal/0078_users_notebooks.sql`,
//! `migrations/internal/0082_users_charts.sql`), the allowed writes in the
//! `user_allowed_writes` table (`migrations/internal/0017_user_allowed_writes.sql`,
//! its kinds in `write_kinds` since `migrations/internal/0038_write_kinds.sql`).
//! Synchronous functions (`rusqlite`), called from blocking tasks.

use crate::chart_settings::ChartPreferences;
use crate::error_detail::{ErrorDetail, Field};
use std::time::Duration;

use prisme_connectors::api::{OpenOptions, ZonedText};
use prisme_connectors::location::RemoteLimits;
use prisme_dialects::classify::WriteKind;
use prisme_dialects::qualified::QualifiedKind;
use rusqlite::{Connection, params};
use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// Row limits offered to the user. The only place to change to modify the list.
pub(crate) const ROW_LIMIT_CHOICES: [u32; 5] = [1_000, 2_000, 5_000, 10_000, 50_000];

/// Bounds of a retention (console, closed editors), in days: the database
/// checks the same.
pub(crate) const RETENTION_DAYS: std::ops::RangeInclusive<u16> = 1..=3650;

/// Bounds of the indentation of the SQL editor, in spaces: the database checks the same.
pub(crate) const INDENT_SIZE: std::ops::RangeInclusive<u8> = 1..=8;

/// Bounds of the delay between the last change of the text of an SQL
/// editor and its save, in milliseconds: from 0.1 s to 10 s. The database
/// checks the same.
pub(crate) const EDITOR_SAVE_MS: std::ops::RangeInclusive<u32> = 100..=10_000;

/// Bounds of the largest text of an SQL editor that is saved, in megabytes
/// (10^6 bytes) of UTF-8: up to 50 MB, so that a text saved can still run,
/// its run request staying under the largest message of a session
/// (`query_session::MESSAGE_MAX_BYTES`, 64 MB). The database checks the
/// same.
pub(crate) const EDITOR_MAX_MEGABYTES: std::ops::RangeInclusive<u32> = 1..=50;

/// A megabyte, in bytes: the sizes shown to the user are in units of the SI.
pub(crate) const MEGABYTE: usize = 1_000_000;

/// Bounds of the longest text of a `GROUP_CONCAT`, in bytes: from room for a
/// few values to 1 MB, about the default `group_concat_max_len` of MariaDB
/// (1,048,576 bytes). The database checks the same.
pub(crate) const CONCAT_MAX_BYTES: std::ops::RangeInclusive<u32> = 100..=1_000_000;

/// Bounds of the shortest delay between the starts of two computations of the
/// Pivoteur during the reception of the rows, in milliseconds: from 0.2 s to
/// one minute. The database checks the same.
pub(crate) const PIVOT_REFRESH_MS: std::ops::RangeInclusive<u32> = 200..=60_000;

/// Bounds of the wait for the connection to a web server, in seconds. The
/// database checks the same.
pub(crate) const REMOTE_CONNECT_TIMEOUT_SECONDS: std::ops::RangeInclusive<u32> = 1..=300;

/// Bounds of the wait for a whole download, in minutes: up to a day. The
/// database checks the same.
pub(crate) const REMOTE_DOWNLOAD_TIMEOUT_MINUTES: std::ops::RangeInclusive<u32> = 1..=1_440;

/// Bounds of the largest remote file downloaded, in megabytes: up to
/// 100 GB. The database checks the same.
pub(crate) const REMOTE_MAX_MEGABYTES: std::ops::RangeInclusive<u32> = 1..=100_000;

/// Bounds of the days after which an unused copy of a remote file is
/// deleted. The database checks the same.
pub(crate) const REMOTE_CACHE_DAYS: std::ops::RangeInclusive<u32> = 1..=3_650;

/// Bounds of the largest automatic height of the SQL of a cell, in lines. The
/// database checks the same.
pub(crate) const NOTEBOOK_SQL_LINES: std::ops::RangeInclusive<u32> = 4..=50;

/// Bounds of the height of a result in a notebook, in rows. The database
/// checks the same.
pub(crate) const NOTEBOOK_RESULT_ROWS: std::ops::RangeInclusive<u32> = 3..=50;

/// Bounds of the width of the column of a notebook, in percent of the room.
/// The database checks the same.
pub(crate) const NOTEBOOK_WIDTH_PERCENT: std::ops::RangeInclusive<u32> = 50..=100;

/// Bounds of the links between cells drawn side by side in the list of a
/// notebook. The database checks the same.
pub(crate) const NOTEBOOK_LINK_LEVELS: std::ops::RangeInclusive<u32> = 1..=20;

/// Bounds of the gap between two of these links, in pixels. The database
/// checks the same.
pub(crate) const NOTEBOOK_LINK_GAP: std::ops::RangeInclusive<u32> = 2..=8;

/// Longest name of a time zone, in characters. The database checks the
/// same.
pub(crate) const TIME_ZONE_MAX_LENGTH: usize = 64;

/// Longest code of a language of the interface, in characters. The database
/// checks the same.
pub(crate) const LANGUAGE_MAX_LENGTH: usize = 8;

/// Settings of a user, as returned by the API.
#[derive(Debug, Serialize, TS)]
#[ts(export)]
pub(crate) struct Settings {
    /// Default row limit.
    pub row_limit: u32,
    /// Allowed limits, to build the interface's list of choices.
    #[ts(type = "Array<number>")]
    pub row_limit_choices: &'static [u32],
    /// Are the query sessions in read-only mode? On by default: the database
    /// then refuses the writes too.
    pub read_only_session: bool,
    /// Writes allowed when the sessions are not read-only, in the order of
    /// `WriteKind::ALL`; none by default.
    pub allowed_writes: Vec<WriteKind>,
    /// Kinds of statement that must name the database of their object
    /// (`DROP TABLE shop.orders`, not `DROP TABLE orders`), in the order of
    /// `QualifiedKind::ALL`; all of them by default.
    pub qualified_names: Vec<QualifiedKind>,
    /// Days the queries of the console's history are kept, 30 by default.
    pub history_retention_days: u16,
    /// Days the lines of the console's debug log are kept, 30 by default.
    pub debug_retention_days: u16,
    /// Days a closed editor stays reopenable, 1 by default.
    pub closed_editors_retention_days: u16,
    /// Spaces of an indentation level in the SQL editor, 4 by default.
    pub indent_size: u8,
    /// Delay between the last change of the text of an SQL editor and its
    /// save, in milliseconds, 1000 by default.
    pub editor_save_ms: u32,
    /// Largest text of an SQL editor that is saved, in megabytes of UTF-8,
    /// 10 by default.
    pub editor_max_megabytes: u32,
    /// Longest text of a `GROUP_CONCAT` of the Pivoteur, in bytes of UTF-8,
    /// 1000 by default.
    pub concat_max_bytes: u32,
    /// Shortest delay between the starts of two computations of the table of
    /// the Pivoteur while the rows of a result are being received, in
    /// milliseconds, 1000 by default.
    pub pivot_refresh_ms: u32,
    /// Longest wait for the connection to a web server of a remote
    /// database, in seconds, 10 by default.
    pub remote_connect_timeout_seconds: u32,
    /// Longest wait for the whole download of a remote database, in
    /// minutes, 5 by default.
    pub remote_download_timeout_minutes: u32,
    /// Largest remote database downloaded, in megabytes, 1000 by default.
    pub remote_max_megabytes: u32,
    /// Days after which a copy of a remote database no session opened is
    /// deleted from the cache, 30 by default.
    pub remote_cache_days: u32,
    /// Time zone of the sessions of the engines that keep one per session
    /// (DuckDB), an IANA name (`Europe/Paris`); empty, that of the system
    /// (default).
    pub time_zone: String,
    /// How a timestamp with time zone is written in a result: in the time
    /// zone of the session by default.
    pub zoned_text: ZonedText,
    /// Language of the interface, the code of one of its languages (`fr`);
    /// empty, the first language of the browser that Prisme has, English
    /// otherwise (default).
    pub language: String,
    /// Largest automatic height of the SQL of a cell of a notebook, in lines,
    /// 10 by default.
    pub notebook_sql_lines: u32,
    /// Height of a result in a notebook, in rows, 8 by default.
    pub notebook_result_rows: u32,
    /// Width of the column of a new notebook, in percent of the room, 100 by
    /// default.
    pub notebook_width_percent: u32,
    /// Links between cells drawn side by side in the list of a notebook, 10 by
    /// default; beyond, they share the last level.
    pub notebook_link_levels: u32,
    /// Gap between two of these links, in pixels, 3 by default.
    pub notebook_link_gap: u32,
    /// Settings of the charts and palettes of the user, empty by default.
    pub charts: ChartPreferences,
}

impl Settings {
    /// How the sessions of the user open: read-only or not, in their time
    /// zone, their timestamps written as they chose.
    pub(crate) fn open_options(&self) -> OpenOptions {
        OpenOptions {
            read_only: self.read_only_session,
            time_zone: (!self.time_zone.is_empty()).then(|| self.time_zone.clone()),
            zoned_text: self.zoned_text,
            ..OpenOptions::default()
        }
    }
}

/// Change of settings requested by the user.
#[derive(Debug, Deserialize, TS)]
#[ts(export)]
pub(crate) struct SettingsUpdate {
    /// New default row limit, among `ROW_LIMIT_CHOICES`.
    pub row_limit: u32,
    /// New read-only mode of the query sessions.
    pub read_only_session: bool,
    /// New writes allowed (the others are not).
    pub allowed_writes: Vec<WriteKind>,
    /// New kinds of statement that must name the database of their object
    /// (the others need not).
    pub qualified_names: Vec<QualifiedKind>,
    /// New retention of the history, in days (`RETENTION_DAYS`).
    pub history_retention_days: u16,
    /// New retention of the debug log, in days (`RETENTION_DAYS`).
    pub debug_retention_days: u16,
    /// New retention of the closed editors, in days (`RETENTION_DAYS`).
    pub closed_editors_retention_days: u16,
    /// New indentation of the SQL editor, in spaces (`INDENT_SIZE`).
    pub indent_size: u8,
    /// New delay before the save of the text of an SQL editor, in
    /// milliseconds (`EDITOR_SAVE_MS`).
    pub editor_save_ms: u32,
    /// New largest text of an SQL editor that is saved, in megabytes
    /// (`EDITOR_MAX_MEGABYTES`).
    pub editor_max_megabytes: u32,
    /// New longest text of a `GROUP_CONCAT`, in bytes (`CONCAT_MAX_BYTES`).
    pub concat_max_bytes: u32,
    /// New shortest delay between two computations of the Pivoteur during the
    /// reception, in milliseconds (`PIVOT_REFRESH_MS`).
    pub pivot_refresh_ms: u32,
    /// New wait for the connection to a web server, in seconds
    /// (`REMOTE_CONNECT_TIMEOUT_SECONDS`).
    pub remote_connect_timeout_seconds: u32,
    /// New wait for a whole download, in minutes
    /// (`REMOTE_DOWNLOAD_TIMEOUT_MINUTES`).
    pub remote_download_timeout_minutes: u32,
    /// New largest remote file, in megabytes (`REMOTE_MAX_MEGABYTES`).
    pub remote_max_megabytes: u32,
    /// New delay of the purge of the cache, in days (`REMOTE_CACHE_DAYS`).
    pub remote_cache_days: u32,
    /// New time zone of the sessions; empty, that of the system.
    pub time_zone: String,
    /// New text of a timestamp with time zone.
    pub zoned_text: ZonedText,
    /// New language of the interface; empty, that of the browser.
    pub language: String,
    /// New largest automatic height of the SQL of a cell, in lines
    /// (`NOTEBOOK_SQL_LINES`).
    pub notebook_sql_lines: u32,
    /// New height of a result in a notebook, in rows (`NOTEBOOK_RESULT_ROWS`).
    pub notebook_result_rows: u32,
    /// New width of the column of a new notebook, in percent
    /// (`NOTEBOOK_WIDTH_PERCENT`).
    pub notebook_width_percent: u32,
    /// New number of links between cells drawn side by side
    /// (`NOTEBOOK_LINK_LEVELS`).
    pub notebook_link_levels: u32,
    /// New gap between two of these links, in pixels (`NOTEBOOK_LINK_GAP`).
    pub notebook_link_gap: u32,
    /// New settings of the charts and palettes.
    pub charts: ChartPreferences,
}

/// Errors of settings management.
#[derive(Debug, thiserror::Error)]
pub(crate) enum SettingsError {
    /// Limit outside the list of choices.
    #[error("row_limit: {0} is not allowed, possible choices: {choices:?}", choices = ROW_LIMIT_CHOICES)]
    InvalidRowLimit(u32),

    /// Retention out of its bounds.
    #[error("{field}: between {min} and {max} days", min = RETENTION_DAYS.start(), max = RETENTION_DAYS.end())]
    RetentionOutOfRange {
        /// Field out of its bounds.
        field: Field,
    },

    /// Indentation out of its bounds.
    #[error("indent_size: between {min} and {max} spaces", min = INDENT_SIZE.start(), max = INDENT_SIZE.end())]
    IndentSizeOutOfRange,

    /// Delay before the save of the text of an SQL editor out of its bounds.
    #[error("editor_save_ms: between {min} and {max} milliseconds", min = EDITOR_SAVE_MS.start(), max = EDITOR_SAVE_MS.end())]
    EditorSaveMsOutOfRange,

    /// Largest text of an SQL editor out of its bounds.
    #[error("editor_max_megabytes: between {min} and {max} megabytes", min = EDITOR_MAX_MEGABYTES.start(), max = EDITOR_MAX_MEGABYTES.end())]
    EditorMaxMegabytesOutOfRange,

    /// Longest text of a `GROUP_CONCAT` out of its bounds.
    #[error("concat_max_bytes: between {min} and {max} bytes", min = CONCAT_MAX_BYTES.start(), max = CONCAT_MAX_BYTES.end())]
    ConcatMaxBytesOutOfRange,

    /// Delay between two computations of the Pivoteur out of its bounds.
    #[error("pivot_refresh_ms: between {min} and {max} milliseconds", min = PIVOT_REFRESH_MS.start(), max = PIVOT_REFRESH_MS.end())]
    PivotRefreshMsOutOfRange,

    /// A preference of the remote locations or of the notebooks out of its
    /// bounds.
    #[error("{field}: between {min} and {max}")]
    OutOfRange {
        /// Field out of its bounds.
        field: Field,
        /// Smallest value allowed.
        min: u32,
        /// Largest value allowed.
        max: u32,
    },

    /// A time zone that is no name of the IANA database.
    #[error("time_zone: \"{0}\" is no name of a time zone")]
    InvalidTimeZone(String),

    /// A language that is no code of a language.
    #[error("language: \"{0}\" is no code of a language")]
    InvalidLanguage(String),

    /// Settings of the charts too long, or a palette without a name or whose
    /// colors are none.
    #[error("charts: settings too long, or a palette that cannot be read")]
    InvalidCharts,

    /// Error of the internal database.
    #[error("internal database: {0}")]
    Sqlite(#[from] rusqlite::Error),
}

impl SettingsError {
    /// What went wrong, for the interface; `Internal` for a failure of the
    /// internal database, detailed in the log only.
    pub(crate) fn detail(&self) -> ErrorDetail {
        match self {
            Self::InvalidRowLimit(value) => ErrorDetail::RowLimitNotAllowed {
                value: *value,
                choices: ROW_LIMIT_CHOICES.to_vec(),
            },
            Self::RetentionOutOfRange { field } => ErrorDetail::FieldRange {
                field: *field,
                min: (*RETENTION_DAYS.start()).into(),
                max: (*RETENTION_DAYS.end()).into(),
            },
            Self::IndentSizeOutOfRange => ErrorDetail::FieldRange {
                field: Field::IndentSize,
                min: (*INDENT_SIZE.start()).into(),
                max: (*INDENT_SIZE.end()).into(),
            },
            Self::EditorSaveMsOutOfRange => ErrorDetail::FieldRange {
                field: Field::EditorSaveMs,
                min: *EDITOR_SAVE_MS.start(),
                max: *EDITOR_SAVE_MS.end(),
            },
            Self::EditorMaxMegabytesOutOfRange => ErrorDetail::FieldRange {
                field: Field::EditorMaxMegabytes,
                min: *EDITOR_MAX_MEGABYTES.start(),
                max: *EDITOR_MAX_MEGABYTES.end(),
            },
            Self::ConcatMaxBytesOutOfRange => ErrorDetail::FieldRange {
                field: Field::ConcatMaxBytes,
                min: *CONCAT_MAX_BYTES.start(),
                max: *CONCAT_MAX_BYTES.end(),
            },
            Self::PivotRefreshMsOutOfRange => ErrorDetail::FieldRange {
                field: Field::PivotRefreshMs,
                min: *PIVOT_REFRESH_MS.start(),
                max: *PIVOT_REFRESH_MS.end(),
            },
            Self::InvalidTimeZone(value) => ErrorDetail::InvalidTimeZone {
                value: value.clone(),
            },
            Self::InvalidLanguage(value) => ErrorDetail::InvalidLanguage {
                value: value.clone(),
            },
            Self::InvalidCharts => ErrorDetail::InvalidCharts,
            Self::OutOfRange { field, min, max } => ErrorDetail::FieldRange {
                field: *field,
                min: *min,
                max: *max,
            },
            Self::Sqlite(_) => ErrorDetail::Internal,
        }
    }
}

/// Checks that a row limit is among the allowed choices.
pub(crate) fn check_row_limit(row_limit: u32) -> Result<u32, SettingsError> {
    if ROW_LIMIT_CHOICES.contains(&row_limit) {
        Ok(row_limit)
    } else {
        Err(SettingsError::InvalidRowLimit(row_limit))
    }
}

/// Checks the row limit, the retentions, the indentation, the delay before
/// the save of the text of an editor, the longest text of a `GROUP_CONCAT`
/// and the delay between two computations of the Pivoteur of an update.
///
/// # Errors
///
/// Returns `SettingsError::InvalidRowLimit` if the limit is not among
/// `ROW_LIMIT_CHOICES`, `SettingsError::RetentionOutOfRange` if a retention
/// is out of `RETENTION_DAYS`, `SettingsError::IndentSizeOutOfRange` if the
/// indentation is out of `INDENT_SIZE`, `SettingsError::EditorSaveMsOutOfRange`
/// if the delay before the save of the text is out of `EDITOR_SAVE_MS`,
/// `SettingsError::EditorMaxMegabytesOutOfRange` if the largest text is out
/// of `EDITOR_MAX_MEGABYTES`,
/// `SettingsError::ConcatMaxBytesOutOfRange`
/// if the longest text is out of `CONCAT_MAX_BYTES`,
/// `SettingsError::PivotRefreshMsOutOfRange` if the delay is out of
/// `PIVOT_REFRESH_MS`, `SettingsError::OutOfRange` if a preference of
/// the remote locations (`REMOTE_*`) or of the notebooks (`NOTEBOOK_*`) is out
/// of its bounds, `SettingsError::InvalidCharts` if the settings of the charts
/// cannot be kept.
pub(crate) fn check_update(update: &SettingsUpdate) -> Result<(), SettingsError> {
    check_row_limit(update.row_limit)?;
    for (field, days) in [
        (Field::HistoryRetentionDays, update.history_retention_days),
        (Field::DebugRetentionDays, update.debug_retention_days),
        (
            Field::ClosedEditorsRetentionDays,
            update.closed_editors_retention_days,
        ),
    ] {
        if !RETENTION_DAYS.contains(&days) {
            return Err(SettingsError::RetentionOutOfRange { field });
        }
    }
    if !INDENT_SIZE.contains(&update.indent_size) {
        return Err(SettingsError::IndentSizeOutOfRange);
    }
    if !EDITOR_SAVE_MS.contains(&update.editor_save_ms) {
        return Err(SettingsError::EditorSaveMsOutOfRange);
    }
    if !EDITOR_MAX_MEGABYTES.contains(&update.editor_max_megabytes) {
        return Err(SettingsError::EditorMaxMegabytesOutOfRange);
    }
    if !is_time_zone_name(&update.time_zone) {
        return Err(SettingsError::InvalidTimeZone(update.time_zone.clone()));
    }
    if !is_language_code(&update.language) {
        return Err(SettingsError::InvalidLanguage(update.language.clone()));
    }
    if !update.charts.is_valid() {
        return Err(SettingsError::InvalidCharts);
    }
    if !CONCAT_MAX_BYTES.contains(&update.concat_max_bytes) {
        return Err(SettingsError::ConcatMaxBytesOutOfRange);
    }
    if !PIVOT_REFRESH_MS.contains(&update.pivot_refresh_ms) {
        return Err(SettingsError::PivotRefreshMsOutOfRange);
    }
    for (field, value, bounds) in [
        (
            Field::RemoteConnectTimeoutSeconds,
            update.remote_connect_timeout_seconds,
            REMOTE_CONNECT_TIMEOUT_SECONDS,
        ),
        (
            Field::RemoteDownloadTimeoutMinutes,
            update.remote_download_timeout_minutes,
            REMOTE_DOWNLOAD_TIMEOUT_MINUTES,
        ),
        (
            Field::RemoteMaxMegabytes,
            update.remote_max_megabytes,
            REMOTE_MAX_MEGABYTES,
        ),
        (
            Field::RemoteCacheDays,
            update.remote_cache_days,
            REMOTE_CACHE_DAYS,
        ),
        (
            Field::NotebookSqlLines,
            update.notebook_sql_lines,
            NOTEBOOK_SQL_LINES,
        ),
        (
            Field::NotebookResultRows,
            update.notebook_result_rows,
            NOTEBOOK_RESULT_ROWS,
        ),
        (
            Field::NotebookWidthPercent,
            update.notebook_width_percent,
            NOTEBOOK_WIDTH_PERCENT,
        ),
        (
            Field::NotebookLinkLevels,
            update.notebook_link_levels,
            NOTEBOOK_LINK_LEVELS,
        ),
        (
            Field::NotebookLinkGap,
            update.notebook_link_gap,
            NOTEBOOK_LINK_GAP,
        ),
    ] {
        if !bounds.contains(&value) {
            return Err(SettingsError::OutOfRange {
                field,
                min: *bounds.start(),
                max: *bounds.end(),
            });
        }
    }
    Ok(())
}

/// Could `name` be a time zone of the IANA database (`Europe/Paris`,
/// `America/Argentina/Buenos_Aires`, `UTC`, `Etc/GMT+5`), or empty for that
/// of the system? Its letters, digits, `/`, `_`, `+` and `-` only, at most
/// `TIME_ZONE_MAX_LENGTH`; the engine refuses an unknown one when a session
/// opens.
fn is_time_zone_name(name: &str) -> bool {
    name.chars().count() <= TIME_ZONE_MAX_LENGTH
        && name
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '/' | '_' | '+' | '-'))
        && !name.starts_with('/')
        && !name.contains("//")
}

/// Could `code` be the code of a language of the interface (`fr`, `pt`), or
/// empty for that of the browser? Lowercase ASCII letters only, at most
/// `LANGUAGE_MAX_LENGTH`. The interface knows its languages: a code it does not
/// have is ignored there, and the browser's language is used.
fn is_language_code(code: &str) -> bool {
    code.chars().count() <= LANGUAGE_MAX_LENGTH && code.chars().all(|c| c.is_ascii_lowercase())
}

/// Reads the settings of user `user_id`.
pub(crate) fn load(db: &Connection, user_id: i64) -> Result<Settings, SettingsError> {
    let settings = db.query_row(
        "SELECT row_limit, read_only_session, history_retention_days, debug_retention_days,
                indent_size, concat_max_bytes, pivot_refresh_ms, remote_connect_timeout_seconds,
                remote_download_timeout_minutes, remote_max_megabytes, remote_cache_days,
                closed_editors_retention_days, time_zone, zoned_text, editor_save_ms,
                editor_max_megabytes, language, notebook_sql_lines, notebook_result_rows,
                notebook_width_percent, notebook_link_levels, notebook_link_gap, charts
         FROM users WHERE id = ?1",
        params![user_id],
        |row| {
            Ok(Settings {
                row_limit: row.get(0)?,
                row_limit_choices: &ROW_LIMIT_CHOICES,
                read_only_session: row.get(1)?,
                allowed_writes: Vec::new(),
                qualified_names: Vec::new(),
                history_retention_days: row.get(2)?,
                debug_retention_days: row.get(3)?,
                closed_editors_retention_days: row.get(11)?,
                indent_size: row.get(4)?,
                editor_save_ms: row.get(14)?,
                editor_max_megabytes: row.get(15)?,
                concat_max_bytes: row.get(5)?,
                pivot_refresh_ms: row.get(6)?,
                remote_connect_timeout_seconds: row.get(7)?,
                remote_download_timeout_minutes: row.get(8)?,
                remote_max_megabytes: row.get(9)?,
                remote_cache_days: row.get(10)?,
                time_zone: row.get(12)?,
                zoned_text: ZonedText::from_key(&row.get::<_, String>(13)?).unwrap_or_default(),
                language: row.get(16)?,
                notebook_sql_lines: row.get(17)?,
                notebook_result_rows: row.get(18)?,
                notebook_width_percent: row.get(19)?,
                notebook_link_levels: row.get(20)?,
                notebook_link_gap: row.get(21)?,
                charts: serde_json::from_str(&row.get::<_, String>(22)?).unwrap_or_default(),
            })
        },
    )?;
    Ok(Settings {
        allowed_writes: allowed_writes(db, user_id)?,
        qualified_names: qualified_names(db, user_id)?,
        ..settings
    })
}

/// Kinds of statement that user `user_id` requires to name their database:
/// all those whose guard is not switched off, in the order of
/// `QualifiedKind::ALL`.
fn qualified_names(db: &Connection, user_id: i64) -> Result<Vec<QualifiedKind>, rusqlite::Error> {
    let mut statement = db.prepare("SELECT kind FROM user_unqualified_names WHERE user_id = ?1")?;
    let switched_off = statement
        .query_map(params![user_id], |row| row.get::<_, String>(0))?
        .collect::<Result<Vec<_>, _>>()?;
    Ok(QualifiedKind::ALL
        .into_iter()
        .filter(|kind| !switched_off.iter().any(|name| name == kind.as_str()))
        .collect())
}

/// Does user `user_id` allow the writes of kind `kind`?
///
/// # Errors
///
/// Fails if the internal database cannot be read.
pub(crate) fn allows(
    db: &Connection,
    user_id: i64,
    kind: WriteKind,
) -> Result<bool, rusqlite::Error> {
    Ok(allowed_writes(db, user_id)?.contains(&kind))
}

/// Writes allowed to user `user_id`, in the order of `WriteKind::ALL`.
fn allowed_writes(db: &Connection, user_id: i64) -> Result<Vec<WriteKind>, rusqlite::Error> {
    let mut statement = db.prepare("SELECT kind FROM user_allowed_writes WHERE user_id = ?1")?;
    let names = statement
        .query_map(params![user_id], |row| row.get::<_, String>(0))?
        .collect::<Result<Vec<_>, _>>()?;
    Ok(WriteKind::ALL
        .into_iter()
        .filter(|kind| names.iter().any(|name| name == kind.as_str()))
        .collect())
}

/// Changes the settings of user `user_id` and returns the updated settings.
pub(crate) fn update(
    db: &Connection,
    user_id: i64,
    update: &SettingsUpdate,
) -> Result<Settings, SettingsError> {
    check_update(update)?;
    let charts = serde_json::to_string(&update.charts).map_err(|_| SettingsError::InvalidCharts)?;
    let transaction = db.unchecked_transaction()?;
    transaction.execute(
        "UPDATE users SET row_limit = ?1, read_only_session = ?2,
                history_retention_days = ?3, debug_retention_days = ?4, indent_size = ?5,
                concat_max_bytes = ?6, pivot_refresh_ms = ?7, remote_connect_timeout_seconds = ?8,
                remote_download_timeout_minutes = ?9, remote_max_megabytes = ?10,
                remote_cache_days = ?11, closed_editors_retention_days = ?12,
                time_zone = ?13, zoned_text = ?14, editor_save_ms = ?15,
                editor_max_megabytes = ?16, language = ?17, notebook_sql_lines = ?18,
                notebook_result_rows = ?19, notebook_width_percent = ?20,
                notebook_link_levels = ?21, notebook_link_gap = ?22, charts = ?23
         WHERE id = ?24",
        params![
            update.row_limit,
            update.read_only_session,
            update.history_retention_days,
            update.debug_retention_days,
            update.indent_size,
            update.concat_max_bytes,
            update.pivot_refresh_ms,
            update.remote_connect_timeout_seconds,
            update.remote_download_timeout_minutes,
            update.remote_max_megabytes,
            update.remote_cache_days,
            update.closed_editors_retention_days,
            update.time_zone,
            update.zoned_text.key(),
            update.editor_save_ms,
            update.editor_max_megabytes,
            update.language,
            update.notebook_sql_lines,
            update.notebook_result_rows,
            update.notebook_width_percent,
            update.notebook_link_levels,
            update.notebook_link_gap,
            charts,
            user_id
        ],
    )?;
    transaction.execute(
        "DELETE FROM user_allowed_writes WHERE user_id = ?1",
        params![user_id],
    )?;
    for kind in &update.allowed_writes {
        transaction.execute(
            "INSERT OR IGNORE INTO user_allowed_writes (user_id, kind) VALUES (?1, ?2)",
            params![user_id, kind.as_str()],
        )?;
    }
    transaction.execute(
        "DELETE FROM user_unqualified_names WHERE user_id = ?1",
        params![user_id],
    )?;
    for kind in QualifiedKind::ALL
        .into_iter()
        .filter(|kind| !update.qualified_names.contains(kind))
    {
        transaction.execute(
            "INSERT INTO user_unqualified_names (user_id, kind) VALUES (?1, ?2)",
            params![user_id, kind.as_str()],
        )?;
    }
    transaction.commit()?;
    load(db, user_id)
}

/// Limits of the reading of the remote locations of user `user_id`, as their
/// preferences set them.
pub(crate) fn remote_limits(db: &Connection, user_id: i64) -> rusqlite::Result<RemoteLimits> {
    db.query_row(
        "SELECT remote_connect_timeout_seconds, remote_download_timeout_minutes, remote_max_megabytes
         FROM users WHERE id = ?1",
        params![user_id],
        |row| {
            Ok(RemoteLimits {
                connect_timeout: Duration::from_secs(row.get::<_, u32>(0)?.into()),
                download_timeout: Duration::from_secs(60 * u64::from(row.get::<_, u32>(1)?)),
                max_bytes: u64::from(row.get::<_, u32>(2)?) * MEGABYTE as u64,
            })
        },
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::store;

    /// Update with the default values, except the row limit `row_limit`.
    fn update_of(row_limit: u32) -> SettingsUpdate {
        SettingsUpdate {
            row_limit,
            read_only_session: true,
            allowed_writes: Vec::new(),
            qualified_names: QualifiedKind::ALL.to_vec(),
            history_retention_days: 30,
            debug_retention_days: 30,
            closed_editors_retention_days: 1,
            indent_size: 4,
            editor_save_ms: 1000,
            editor_max_megabytes: 10,
            concat_max_bytes: 1000,
            pivot_refresh_ms: 1000,
            remote_connect_timeout_seconds: 10,
            remote_download_timeout_minutes: 5,
            remote_max_megabytes: 1000,
            remote_cache_days: 30,
            time_zone: String::new(),
            zoned_text: ZonedText::Session,
            language: String::new(),
            notebook_sql_lines: 10,
            notebook_result_rows: 8,
            notebook_width_percent: 100,
            notebook_link_levels: 10,
            notebook_link_gap: 3,
            charts: ChartPreferences::default(),
        }
    }

    #[test]
    fn keeps_the_settings_of_the_charts() {
        let db = store::open_in_memory();
        let user_id = store::ensure_user(&db, "charts@example.com").unwrap();
        assert_eq!(
            load(&db, user_id).unwrap().charts,
            ChartPreferences::default()
        );

        let mut change = update_of(1_000);
        change.charts = serde_json::from_value(serde_json::json!({
            "values": { "palette": "shop", "line.width": 3 },
            "palettes": [{ "id": "shop", "name": "Shop",
                           "colors": [["#217bf4", "#85b6ff", "#004ba5"]] }]
        }))
        .unwrap();
        update(&db, user_id, &change).unwrap();
        assert_eq!(load(&db, user_id).unwrap().charts, change.charts);

        change.charts.palettes[0].name.clear();
        assert!(matches!(
            update(&db, user_id, &change),
            Err(SettingsError::InvalidCharts)
        ));
    }

    #[test]
    fn keeps_the_language_of_the_interface() {
        let db = store::open_in_memory();
        let user_id = store::ensure_user(&db, "lang@example.com").unwrap();
        assert_eq!(load(&db, user_id).unwrap().language, "");

        let mut change = update_of(1_000);
        change.language = "de".to_string();
        assert_eq!(update(&db, user_id, &change).unwrap().language, "de");
        assert_eq!(load(&db, user_id).unwrap().language, "de");

        change.language = String::new();
        assert_eq!(update(&db, user_id, &change).unwrap().language, "");

        for refused in ["fr-CA", "FR", "f r", "français", "abcdefghi", "fr'; --"] {
            change.language = refused.to_string();
            assert!(
                matches!(
                    update(&db, user_id, &change),
                    Err(SettingsError::InvalidLanguage(_))
                ),
                "{refused}"
            );
        }
    }

    #[test]
    fn keeps_the_time_zone_and_the_text_of_the_timestamps() {
        let db = store::open_in_memory();
        let user_id = store::ensure_user(&db, "tz@example.com").unwrap();
        let settings = load(&db, user_id).unwrap();
        assert_eq!(settings.time_zone, "");
        assert_eq!(settings.zoned_text, ZonedText::Session);
        let options = settings.open_options();
        assert_eq!(options.time_zone, None);
        assert!(options.read_only);

        let mut change = update_of(1_000);
        change.time_zone = "America/Argentina/Buenos_Aires".to_string();
        change.zoned_text = ZonedText::Utc;
        let settings = update(&db, user_id, &change).unwrap();
        assert_eq!(settings.zoned_text, ZonedText::Utc);
        let options = load(&db, user_id).unwrap().open_options();
        assert_eq!(
            options.time_zone.as_deref(),
            Some("America/Argentina/Buenos_Aires")
        );
        assert_eq!(options.zoned_text, ZonedText::Utc);

        for refused in ["Europe/Paris'; --", "/etc/passwd", "a//b", &"x".repeat(65)] {
            change.time_zone = refused.to_string();
            assert!(
                matches!(
                    update(&db, user_id, &change),
                    Err(SettingsError::InvalidTimeZone(_))
                ),
                "{refused}"
            );
        }
    }

    #[test]
    fn keeps_the_preferences_of_the_remote_locations_within_their_bounds() {
        let db = store::open_in_memory();
        let user_id = store::ensure_user(&db, "a@example.com").unwrap();
        let saved = load(&db, user_id).unwrap();
        // The defaults of decision 15 (docs/roadmaps/SQLITE.md).
        assert_eq!(
            (
                saved.remote_connect_timeout_seconds,
                saved.remote_download_timeout_minutes,
                saved.remote_max_megabytes,
                saved.remote_cache_days
            ),
            (10, 5, 1000, 30)
        );

        let mut changed = update_of(1_000);
        changed.remote_connect_timeout_seconds = 3;
        changed.remote_download_timeout_minutes = 60;
        changed.remote_max_megabytes = 10;
        changed.remote_cache_days = 7;
        let saved = update(&db, user_id, &changed).unwrap();
        assert_eq!(
            (
                saved.remote_connect_timeout_seconds,
                saved.remote_download_timeout_minutes,
                saved.remote_max_megabytes,
                saved.remote_cache_days
            ),
            (3, 60, 10, 7)
        );

        changed.remote_cache_days = 0;
        assert!(matches!(
            update(&db, user_id, &changed),
            Err(SettingsError::OutOfRange {
                field: Field::RemoteCacheDays,
                ..
            })
        ));
        changed.remote_cache_days = 7;
        changed.remote_max_megabytes = 100_001;
        assert!(matches!(
            check_update(&changed),
            Err(SettingsError::OutOfRange {
                field: Field::RemoteMaxMegabytes,
                ..
            })
        ));
    }

    #[test]
    fn keeps_the_preferences_of_the_notebooks_within_their_bounds() {
        let db = store::open_in_memory();
        let user_id = store::ensure_user(&db, "a@example.com").unwrap();
        let read = |settings: Settings| {
            (
                settings.notebook_sql_lines,
                settings.notebook_result_rows,
                settings.notebook_width_percent,
                settings.notebook_link_levels,
                settings.notebook_link_gap,
            )
        };
        assert_eq!(read(load(&db, user_id).unwrap()), (10, 8, 100, 10, 3));

        let mut changed = update_of(1_000);
        changed.notebook_sql_lines = 50;
        changed.notebook_result_rows = 3;
        changed.notebook_width_percent = 50;
        changed.notebook_link_levels = 20;
        changed.notebook_link_gap = 8;
        assert_eq!(
            read(update(&db, user_id, &changed).unwrap()),
            (50, 3, 50, 20, 8)
        );

        changed.notebook_width_percent = 49;
        assert_eq!(
            update(&db, user_id, &changed).unwrap_err().detail(),
            ErrorDetail::FieldRange {
                field: Field::NotebookWidthPercent,
                min: 50,
                max: 100
            }
        );
        // The database refuses the same bounds.
        for refused in [
            "notebook_sql_lines = 3",
            "notebook_result_rows = 51",
            "notebook_width_percent = 101",
            "notebook_link_levels = 0",
            "notebook_link_gap = 9",
        ] {
            let written = db.execute(&format!("UPDATE users SET {refused}"), []);
            assert!(written.is_err(), "{refused}");
        }
    }

    #[test]
    fn allows_no_write_by_default_then_the_writes_chosen() {
        let db = store::open_in_memory();
        let user_id = store::ensure_user(&db, "a@example.com").unwrap();
        assert!(load(&db, user_id).unwrap().allowed_writes.is_empty());

        // Every kind is accepted by the table, and comes back in its order.
        let mut changed = update_of(1_000);
        changed.allowed_writes = WriteKind::ALL.into_iter().rev().collect();
        assert_eq!(
            update(&db, user_id, &changed).unwrap().allowed_writes,
            WriteKind::ALL.to_vec()
        );

        changed.allowed_writes = vec![WriteKind::Delete, WriteKind::Insert, WriteKind::Insert];
        update(&db, user_id, &changed).unwrap();
        assert_eq!(
            load(&db, user_id).unwrap().allowed_writes,
            vec![WriteKind::Insert, WriteKind::Delete]
        );
    }

    #[test]
    fn default_row_limit_is_1000() {
        let db = store::open_in_memory();
        let user_id = store::ensure_user(&db, "a@example.com").unwrap();
        assert_eq!(load(&db, user_id).unwrap().row_limit, 1_000);
    }

    #[test]
    fn update_accepts_only_the_choices() {
        let db = store::open_in_memory();
        let user_id = store::ensure_user(&db, "a@example.com").unwrap();

        let settings = update(&db, user_id, &update_of(5_000)).unwrap();
        assert_eq!(settings.row_limit, 5_000);

        assert!(matches!(
            update(&db, user_id, &update_of(1_234)),
            Err(SettingsError::InvalidRowLimit(1_234))
        ));
        assert_eq!(load(&db, user_id).unwrap().row_limit, 5_000);
    }

    #[test]
    fn read_only_sessions_are_on_by_default() {
        let db = store::open_in_memory();
        let user_id = store::ensure_user(&db, "a@example.com").unwrap();
        assert!(load(&db, user_id).unwrap().read_only_session);

        let mut changed = update_of(1_000);
        changed.read_only_session = false;
        assert!(!update(&db, user_id, &changed).unwrap().read_only_session);
        assert!(!load(&db, user_id).unwrap().read_only_session);
    }

    #[test]
    fn retentions_are_30_days_by_default_and_stay_in_their_bounds() {
        let db = store::open_in_memory();
        let user_id = store::ensure_user(&db, "a@example.com").unwrap();
        let settings = load(&db, user_id).unwrap();
        assert_eq!(
            (
                settings.history_retention_days,
                settings.debug_retention_days
            ),
            (30, 30)
        );

        let mut changed = update_of(1_000);
        changed.history_retention_days = 3650;
        changed.debug_retention_days = 1;
        let settings = update(&db, user_id, &changed).unwrap();
        assert_eq!(
            (
                settings.history_retention_days,
                settings.debug_retention_days
            ),
            (3650, 1)
        );

        changed.debug_retention_days = 0;
        assert!(matches!(
            update(&db, user_id, &changed),
            Err(SettingsError::RetentionOutOfRange {
                field: Field::DebugRetentionDays
            })
        ));
        changed.debug_retention_days = 1;
        changed.history_retention_days = 3651;
        assert!(update(&db, user_id, &changed).is_err());
        assert_eq!(load(&db, user_id).unwrap().history_retention_days, 3650);
    }

    #[test]
    fn indent_size_is_4_by_default_and_stays_in_its_bounds() {
        let db = store::open_in_memory();
        let user_id = store::ensure_user(&db, "a@example.com").unwrap();
        assert_eq!(load(&db, user_id).unwrap().indent_size, 4);

        let mut changed = update_of(1_000);
        for size in [1, 2, 8] {
            changed.indent_size = size;
            assert_eq!(update(&db, user_id, &changed).unwrap().indent_size, size);
        }

        for size in [0, 9] {
            changed.indent_size = size;
            assert!(matches!(
                update(&db, user_id, &changed),
                Err(SettingsError::IndentSizeOutOfRange)
            ));
        }
        assert_eq!(load(&db, user_id).unwrap().indent_size, 8);
    }

    #[test]
    fn concat_max_bytes_is_1000_by_default_and_stays_in_its_bounds() {
        let db = store::open_in_memory();
        let user_id = store::ensure_user(&db, "a@example.com").unwrap();
        assert_eq!(load(&db, user_id).unwrap().concat_max_bytes, 1000);

        let mut changed = update_of(1_000);
        for bytes in [100, 4000, 1_000_000] {
            changed.concat_max_bytes = bytes;
            assert_eq!(
                update(&db, user_id, &changed).unwrap().concat_max_bytes,
                bytes
            );
        }

        for bytes in [99, 1_000_001] {
            changed.concat_max_bytes = bytes;
            assert!(matches!(
                update(&db, user_id, &changed),
                Err(SettingsError::ConcatMaxBytesOutOfRange)
            ));
        }
        assert_eq!(load(&db, user_id).unwrap().concat_max_bytes, 1_000_000);

        // The database refuses the same bounds.
        let refused = db.execute("UPDATE users SET concat_max_bytes = 99", []);
        assert!(refused.is_err());
    }

    #[test]
    fn pivot_refresh_ms_is_1000_by_default_and_stays_in_its_bounds() {
        let db = store::open_in_memory();
        let user_id = store::ensure_user(&db, "a@example.com").unwrap();
        assert_eq!(load(&db, user_id).unwrap().pivot_refresh_ms, 1000);

        let mut changed = update_of(1_000);
        for delay in [200, 2500, 60_000] {
            changed.pivot_refresh_ms = delay;
            assert_eq!(
                update(&db, user_id, &changed).unwrap().pivot_refresh_ms,
                delay
            );
        }

        for delay in [199, 60_001] {
            changed.pivot_refresh_ms = delay;
            assert!(matches!(
                update(&db, user_id, &changed),
                Err(SettingsError::PivotRefreshMsOutOfRange)
            ));
        }
        assert_eq!(load(&db, user_id).unwrap().pivot_refresh_ms, 60_000);

        // The database refuses the same bounds.
        let refused = db.execute("UPDATE users SET pivot_refresh_ms = 199", []);
        assert!(refused.is_err());
    }

    #[test]
    fn editor_save_ms_is_1000_by_default_and_stays_in_its_bounds() {
        let db = store::open_in_memory();
        let user_id = store::ensure_user(&db, "a@example.com").unwrap();
        assert_eq!(load(&db, user_id).unwrap().editor_save_ms, 1000);

        let mut changed = update_of(1_000);
        for delay in [100, 2500, 10_000] {
            changed.editor_save_ms = delay;
            assert_eq!(
                update(&db, user_id, &changed).unwrap().editor_save_ms,
                delay
            );
        }

        for delay in [99, 10_001] {
            changed.editor_save_ms = delay;
            assert!(matches!(
                update(&db, user_id, &changed),
                Err(SettingsError::EditorSaveMsOutOfRange)
            ));
        }
        assert_eq!(load(&db, user_id).unwrap().editor_save_ms, 10_000);

        // The database refuses the same bounds.
        let refused = db.execute("UPDATE users SET editor_save_ms = 99", []);
        assert!(refused.is_err());
    }

    #[test]
    fn editor_max_megabytes_is_10_by_default_and_stays_in_its_bounds() {
        let db = store::open_in_memory();
        let user_id = store::ensure_user(&db, "a@example.com").unwrap();
        assert_eq!(load(&db, user_id).unwrap().editor_max_megabytes, 10);

        let mut changed = update_of(1_000);
        for megabytes in [1, 25, 50] {
            changed.editor_max_megabytes = megabytes;
            assert_eq!(
                update(&db, user_id, &changed).unwrap().editor_max_megabytes,
                megabytes
            );
        }

        for megabytes in [0, 51] {
            changed.editor_max_megabytes = megabytes;
            let refused = update(&db, user_id, &changed).unwrap_err();
            assert!(matches!(
                refused,
                SettingsError::EditorMaxMegabytesOutOfRange
            ));
            assert_eq!(
                refused.detail(),
                ErrorDetail::FieldRange {
                    field: Field::EditorMaxMegabytes,
                    min: 1,
                    max: 50
                }
            );
        }
        assert_eq!(load(&db, user_id).unwrap().editor_max_megabytes, 50);

        // The database refuses the same bounds.
        for megabytes in [0, 51] {
            let refused = db.execute(
                "UPDATE users SET editor_max_megabytes = ?1",
                params![megabytes],
            );
            assert!(refused.is_err());
        }
    }
}
