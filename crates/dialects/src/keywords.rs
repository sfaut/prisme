//! Keywords of each dialect, shared by the beautifier (capitals, layout) and
//! by the SQL editor's highlighting (API route).
//!
//! One file per dialect, `crates/dialects/keywords/<dialect>.yaml`, edited
//! directly: it is embedded in the executable at compile time. Words are
//! sorted by category (reserved, non-reserved keywords, types, values); a
//! word can carry the version it appeared in (`since`) or was removed in
//! (`until`). The format is described at the top of each file.

use std::collections::{HashMap, HashSet};
use std::sync::OnceLock;

use serde::Deserialize;

use crate::Dialect;

/// Content of a keyword file.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct KeywordFile {
    /// Reserved words.
    reserved: Vec<Entry>,
    /// Non-reserved keywords, unambiguous in practice.
    keywords: Vec<Entry>,
    /// Column types.
    types: Vec<Entry>,
    /// Words that designate a value (`NULL`, `CURRENT_DATE`...).
    literals: Vec<Entry>,
}

/// A word of the file: a plain name, or a name with its versions.
#[derive(Debug, Deserialize)]
#[serde(untagged)]
enum Entry {
    /// Word of all versions.
    Name(String),
    /// Word that appeared, or was removed, in a given version.
    Versioned {
        /// The word.
        name: String,
        /// First version that knows it (included).
        since: Option<String>,
        /// First version that no longer knows it.
        until: Option<String>,
    },
}

impl Entry {
    /// The word as written in the file. Comparisons ignore its case.
    fn name(&self) -> &str {
        match self {
            Self::Name(name) | Self::Versioned { name, .. } => name,
        }
    }

    /// Does the word exist in this server version? Without a known version,
    /// all words are kept.
    fn exists_in(&self, version: Option<&str>) -> bool {
        let (Self::Versioned { since, until, .. }, Some(version)) = (self, version) else {
            return true;
        };
        let version = version_number(version);
        let after_since = since
            .as_deref()
            .is_none_or(|since| version >= version_number(since));
        let before_until = until
            .as_deref()
            .is_none_or(|until| version < version_number(until));
        after_since && before_until
    }
}

/// Keywords of a dialect, in capitals, by category.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Keywords {
    /// Reserved words.
    pub reserved: Vec<String>,
    /// Non-reserved keywords.
    pub keywords: Vec<String>,
    /// Column types.
    pub types: Vec<String>,
    /// Words that designate a value.
    pub literals: Vec<String>,
}

/// Keywords of a dialect, limited to those a server version knows; without
/// a version, all those of the file.
///
/// `version` is the one announced by the server (`8.0.36`,
/// `10.11.11-MariaDB`): only its numbers count.
pub fn keywords(dialect: Dialect, version: Option<&str>) -> Keywords {
    let file = file_of(dialect);
    let names = |entries: &[Entry]| -> Vec<String> {
        entries
            .iter()
            .filter(|entry| entry.exists_in(version))
            .map(|entry| entry.name().to_ascii_uppercase())
            .collect()
    };
    Keywords {
        reserved: names(&file.reserved),
        keywords: names(&file.keywords),
        types: names(&file.types),
        literals: names(&file.literals),
    }
}

/// Entries of a dialect's file, all categories together, whose name is `word`.
fn entries_named(word: &str, dialect: Dialect) -> &'static [&'static Entry] {
    index_of(dialect)
        .entries
        .get(&word.to_ascii_uppercase())
        .map_or(&[], Vec::as_slice)
}

/// Tells whether an unquoted word is a keyword of the dialect in this server
/// version (without a version: all of them): it goes to capitals when the
/// query could not be parsed.
pub(crate) fn is_keyword(word: &str, dialect: Dialect, version: Option<&str>) -> bool {
    entries_named(word, dialect)
        .iter()
        .any(|entry| entry.exists_in(version))
}

/// Tells whether a keyword recognised by the parser exists in this server
/// version: a word missing from the file (non-reserved keyword like `CAST`)
/// is taken as known; a word of the file must exist in the version.
pub(crate) fn is_known_in_version(word: &str, dialect: Dialect, version: Option<&str>) -> bool {
    let entries = entries_named(word, dialect);
    entries.is_empty() || entries.iter().any(|entry| entry.exists_in(version))
}

/// Tells whether a word that the parser takes for a keyword can change case
/// in a dialect whose names are case-sensitive (ClickHouse): a word of the
/// file, in this server version, that names no type (`String`, `Array`).
pub(crate) fn is_case_free(word: &str, dialect: Dialect, version: Option<&str>) -> bool {
    let is = |entry: &Entry| entry.name().eq_ignore_ascii_case(word);
    is_keyword(word, dialect, version) && !file_of(dialect).types.iter().any(is)
}

/// Tells whether an unquoted word is a reserved word that does not designate a
/// value (`SELECT`, `AND`, `IN`, `INT`...): it cannot precede a binary
/// operator. A non-reserved keyword can be a name (`start = 1`), and `END`
/// closes a `CASE` expression (`END + 1`).
pub(crate) fn is_structural_keyword(word: &str, dialect: Dialect) -> bool {
    index_of(dialect)
        .structural
        .contains(&word.to_ascii_uppercase())
}

/// Tells whether an unquoted word is in the reserved words of the file.
pub(crate) fn is_reserved(word: &str, dialect: Dialect) -> bool {
    file_of(dialect)
        .reserved
        .iter()
        .any(|entry| entry.name().eq_ignore_ascii_case(word))
}

/// Lookup tables of a dialect's file, built once: a word is found by its name
/// in capitals, instead of a comparison with each entry of the file.
#[derive(Default)]
struct NameIndex {
    /// Entries of each name, in capitals, all categories together.
    entries: HashMap<String, Vec<&'static Entry>>,
    /// Names of the reserved words and types, in capitals.
    structural: HashSet<String>,
}

/// Lookup tables of a dialect, read only once.
fn index_of(dialect: Dialect) -> &'static NameIndex {
    static INDEXES: [OnceLock<NameIndex>; Dialect::ALL.len()] =
        [const { OnceLock::new() }; Dialect::ALL.len()];
    INDEXES[dialect.index()].get_or_init(|| name_index(file_of(dialect)))
}

/// Builds the lookup tables of a keyword file, read once for the whole program.
fn name_index(file: &'static KeywordFile) -> NameIndex {
    let mut index = NameIndex::default();
    for entry in [&file.reserved, &file.keywords, &file.types, &file.literals]
        .into_iter()
        .flatten()
    {
        index
            .entries
            .entry(entry.name().to_ascii_uppercase())
            .or_default()
            .push(entry);
    }
    index.structural = [&file.reserved, &file.types]
        .into_iter()
        .flatten()
        .map(|entry| entry.name().to_ascii_uppercase())
        .collect();
    index
}

/// Keyword file of a dialect, read only once.
fn file_of(dialect: Dialect) -> &'static KeywordFile {
    static FILES: [OnceLock<KeywordFile>; Dialect::ALL.len()] =
        [const { OnceLock::new() }; Dialect::ALL.len()];
    FILES[dialect.index()].get_or_init(|| parse(dialect.spec().keywords))
}

/// Reads a keyword file. The files are part of the program: a format error is
/// a defect of Prisme, reported by the tests.
fn parse(text: &str) -> KeywordFile {
    yaml_serde::from_str(text).expect("unreadable keyword file")
}

/// Numbers of a version (`10.11.11-MariaDB` gives `[10, 11, 11]`), to compare
/// two versions; missing numbers count as 0.
fn version_number(version: &str) -> [u32; 3] {
    let mut parts = version
        .split(|character: char| !character.is_ascii_digit())
        .take_while(|part| !part.is_empty())
        .map(|part| part.parse().unwrap_or(0));
    [
        parts.next().unwrap_or(0),
        parts.next().unwrap_or(0),
        parts.next().unwrap_or(0),
    ]
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;

    use super::*;

    /// Keywords of the SQLite library Prisme ships, in capitals.
    fn sqlite_library_keywords() -> BTreeSet<String> {
        // SAFETY: the library gives its own static texts, valid for the
        // whole program, by an index below its count.
        let count = unsafe { rusqlite::ffi::sqlite3_keyword_count() };
        (0..count)
            .map(|index| {
                let mut name = std::ptr::null();
                let mut length = 0;
                // SAFETY: see above.
                let bytes = unsafe {
                    rusqlite::ffi::sqlite3_keyword_name(index, &mut name, &mut length);
                    std::slice::from_raw_parts(name.cast::<u8>(), usize::try_from(length).unwrap())
                };
                String::from_utf8(bytes.to_vec()).unwrap()
            })
            .collect()
    }

    /// Versions of PostgreSQL in `tests/fixtures/postgresql/keywords.tsv`.
    const POSTGRESQL_VERSIONS: [&str; 6] = ["12.22", "13.23", "14.25", "15.20", "18.7", "19.0"];

    /// Keywords of `pg_get_keywords()` on the server `version`, in capitals,
    /// with their category (`R`, `U`, `C`, `T`), read from
    /// `tests/fixtures/postgresql/keywords.tsv`.
    fn postgresql_server_keywords(version: &str) -> Vec<(String, String)> {
        let rank = |version: &str| {
            POSTGRESQL_VERSIONS
                .iter()
                .position(|known| *known == version)
        };
        include_str!("../../../tests/fixtures/postgresql/keywords.tsv")
            .lines()
            .filter(|line| !line.starts_with('#'))
            .filter_map(|line| {
                let fields: Vec<&str> = line.split('\t').collect();
                let [word, category, since, until] = fields[..] else {
                    panic!("four fields expected: {line}");
                };
                let known = rank(since) <= rank(version)
                    && (until.is_empty() || rank(version) < rank(until));
                known.then(|| (word.to_uppercase(), category.to_string()))
            })
            .collect()
    }

    #[test]
    fn postgresql_keywords_are_those_of_the_servers() {
        let of = |words: &[String]| words.iter().cloned().collect::<BTreeSet<String>>();
        for version in POSTGRESQL_VERSIONS {
            let server = postgresql_server_keywords(version);
            let file = keywords(Dialect::Postgresql, Some(version));
            let words = |categories: &[&str]| -> BTreeSet<String> {
                server
                    .iter()
                    .filter(|(_, category)| categories.contains(&category.as_str()))
                    .map(|(word, _)| word.clone())
                    .collect()
            };
            // A type or a value keeps its own list, whatever its category.
            let apart = &of(&file.types) | &of(&file.literals);
            assert_eq!(
                of(&file.reserved),
                &words(&["R"]) - &apart,
                "reserved words of {version}"
            );
            assert_eq!(
                of(&file.keywords),
                &words(&["U", "C", "T"]) - &apart,
                "keywords of {version}"
            );
        }
    }

    #[test]
    fn sqlite_keywords_are_those_of_the_library() {
        let library = sqlite_library_keywords();
        let file = keywords(Dialect::Sqlite, None);
        // A reserved word is one SQLite refuses as a table name without quotes.
        let db = rusqlite::Connection::open_in_memory().unwrap();
        let refused: BTreeSet<String> = library
            .iter()
            .filter(|word| {
                db.execute_batch(&format!("CREATE TABLE {word} (x)"))
                    .is_err()
            })
            .cloned()
            .collect();
        let of = |words: &[String]| words.iter().cloned().collect::<BTreeSet<String>>();
        let values: BTreeSet<String> = of(&file.literals).intersection(&library).cloned().collect();
        assert_eq!(
            &of(&file.reserved) | &values.intersection(&refused).cloned().collect(),
            refused
        );
        assert_eq!(
            &of(&file.keywords) | &values.difference(&refused).cloned().collect(),
            &library - &refused
        );
        // Types are no keywords of SQLite.
        assert!(of(&file.types).is_disjoint(&library));
    }

    #[test]
    fn reads_every_dialect_file() {
        for dialect in Dialect::ALL {
            let all = keywords(dialect, None);
            assert!(all.reserved.contains(&"SELECT".to_string()));
            assert!(all.types.contains(&"INT".to_string()));
            assert!(all.literals.contains(&"NULL".to_string()));
            // COMMIT is reserved in SQLite only.
            assert!(is_keyword("COMMIT", dialect, None));
            // CREATE TEMPORARY TABLE, DROP TEMPORARY TABLE.
            assert!(all.keywords.contains(&"TEMPORARY".to_string()));
        }
    }

    #[test]
    fn knows_every_word_of_the_transaction_statements() {
        // Syntax of START TRANSACTION, BEGIN, COMMIT, ROLLBACK, SAVEPOINT,
        // SET TRANSACTION and XA, without their names and values: the same in
        // MySQL and MariaDB, except the options of XA RECOVER.
        let statements = [
            "START TRANSACTION WITH CONSISTENT SNAPSHOT, READ WRITE, READ ONLY",
            "BEGIN WORK",
            "COMMIT WORK AND NO CHAIN NO RELEASE",
            "ROLLBACK WORK AND NO CHAIN NO RELEASE",
            "SAVEPOINT",
            "ROLLBACK WORK TO SAVEPOINT",
            "RELEASE SAVEPOINT",
            "SET GLOBAL TRANSACTION",
            "SET SESSION TRANSACTION ISOLATION LEVEL REPEATABLE READ, READ COMMITTED",
            "READ UNCOMMITTED, SERIALIZABLE",
            "XA START JOIN",
            "XA BEGIN RESUME",
            "XA END SUSPEND FOR MIGRATE",
            "XA PREPARE",
            "XA COMMIT ONE PHASE",
            "XA ROLLBACK",
        ];
        for (dialect, recover) in [
            (Dialect::MySql, "XA RECOVER CONVERT XID"),
            (Dialect::MariaDb, "XA RECOVER FORMAT"),
        ] {
            for word in statements
                .iter()
                .chain([&recover])
                .flat_map(|statement| statement.split([' ', ',']))
                .filter(|word| !word.is_empty())
            {
                assert!(is_keyword(word, dialect, None), "{word} in {dialect:?}");
            }
        }
    }

    #[test]
    fn knows_every_word_of_show_columns() {
        // Syntax of SHOW COLUMNS, without its names and values. MariaDB
        // refuses EXTENDED there (measured on 10.6.3, 12.3.3 and 13.0.2).
        for (dialect, statement) in [
            (
                Dialect::MySql,
                "SHOW EXTENDED FULL COLUMNS FIELDS FROM IN LIKE WHERE",
            ),
            (
                Dialect::MariaDb,
                "SHOW FULL COLUMNS FIELDS FROM IN LIKE WHERE",
            ),
        ] {
            for word in statement.split(' ') {
                assert!(is_keyword(word, dialect, None), "{word} in {dialect:?}");
            }
        }
    }

    #[test]
    fn keeps_only_the_words_of_the_server_version() {
        let reserved = |version| keywords(Dialect::MySql, version).reserved;
        assert!(reserved(Some("8.0.36")).contains(&"WINDOW".to_string()));
        assert!(!reserved(Some("5.7.44")).contains(&"WINDOW".to_string()));
        assert!(reserved(None).contains(&"WINDOW".to_string()));
        assert!(reserved(Some("5.7.44")).contains(&"SELECT".to_string()));
    }

    #[test]
    fn keeps_the_postgresql_words_of_the_server_version() {
        let known = |word, version| is_keyword(word, Dialect::Postgresql, Some(version));
        // PostgreSQL announces `18.7 (Debian 18.7-1.pgdg13+1)`.
        assert!(known("merge", "15.20"));
        assert!(!known("merge", "14.25"));
        assert!(known("recheck", "15.20"));
        assert!(!known("recheck", "18.7 (Debian 18.7-1.pgdg13+1)"));
        let file = keywords(Dialect::Postgresql, Some("12.22"));
        assert!(file.types.contains(&"INT4RANGE".to_string()));
        assert!(!file.types.contains(&"INT4MULTIRANGE".to_string()));
        assert!(!file.literals.contains(&"SYSTEM_USER".to_string()));
    }

    #[test]
    fn compares_versions_by_their_numbers() {
        assert_eq!(version_number("10.11.11-MariaDB"), [10, 11, 11]);
        assert_eq!(version_number("8.0"), [8, 0, 0]);
        assert!(version_number("8.0.36") >= version_number("8.0"));
        assert!(version_number("5.7.44") < version_number("8.0"));
    }

    #[test]
    fn tells_structural_keywords_from_values() {
        assert!(is_keyword("select", Dialect::MySql, None));
        assert!(is_keyword("null", Dialect::MySql, None));
        assert!(!is_keyword("window", Dialect::MySql, Some("5.7.44")));
        assert!(is_known_in_version("cast", Dialect::MySql, Some("5.7.44")));
        assert!(!is_known_in_version(
            "window",
            Dialect::MySql,
            Some("5.7.44")
        ));
        assert!(is_structural_keyword("and", Dialect::MySql));
        assert!(is_structural_keyword("int", Dialect::MySql));
        assert!(!is_structural_keyword("current_date", Dialect::MySql));
        assert!(!is_structural_keyword("temporary", Dialect::MySql));
        assert!(!is_structural_keyword("my_table", Dialect::MySql));
        assert!(!is_keyword("my_table", Dialect::MariaDb, None));
    }

    #[test]
    fn clickhouse_keywords_are_those_of_the_servers() {
        // Abbreviations of the time units, left out of the file.
        const UNITS: [&str; 20] = [
            "CN", "D", "DD", "H", "HH", "M", "MCS", "MI", "MM", "MS", "N", "NS", "Q", "QQ", "S",
            "SS", "WK", "WW", "YY", "YYYY",
        ];
        let of = |words: &[String]| words.iter().cloned().collect::<BTreeSet<String>>();
        for version in ["25.3", "25.8", "26.3", "26.8", "26.12"] {
            let number = version_number(version);
            let server: BTreeSet<String> =
                include_str!("../../../tests/fixtures/clickhouse/keywords.tsv")
                    .lines()
                    .filter(|line| !line.starts_with('#'))
                    .filter_map(|line| {
                        let fields: Vec<&str> = line.split('\t').collect();
                        let [keyword, since, until] = fields[..] else {
                            panic!("three fields expected: {line}");
                        };
                        let known = version_number(since) <= number
                            && (until.is_empty() || number < version_number(until));
                        known.then(|| keyword.to_uppercase())
                    })
                    .flat_map(|keyword| {
                        keyword
                            .split(' ')
                            .map(str::to_string)
                            .collect::<Vec<String>>()
                    })
                    .filter(|word| !UNITS.contains(&word.as_str()))
                    .collect();
            let file = keywords(Dialect::Clickhouse, Some(version));
            let listed = &of(&file.reserved) | &of(&file.keywords);
            // A word that names a type in one version keeps its list in all.
            let all = keywords(Dialect::Clickhouse, None);
            let apart = &of(&all.types) | &of(&all.literals);
            let expected = &server - &apart;
            let differences: Vec<&String> = listed.symmetric_difference(&expected).collect();
            assert!(
                differences.is_empty(),
                "ClickHouse {version}: {differences:?}"
            );
        }
    }
}
