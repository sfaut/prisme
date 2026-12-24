//! Module `csv` of SQLite: a CSV file read as a table, every value as text
//! (`CREATE VIRTUAL TABLE temp.t USING csv(filename = 'D:\data\t.csv',
//! header = yes)`; rule 6 of `CLAUDE.md`).
//!
//! Adapted from the module `csvtab` of rusqlite 0.43.0
//! (<https://github.com/rusqlite/rusqlite>, `src/vtab/csvtab.rs`, licence
//! MIT, Copyright (c) 2014 The rusqlite developers), itself a port of the
//! extension `csv` of SQLite. Its changes:
//!
//! - the path of the file is checked against what the session reaches
//!   (`Reach`) each time a table opens: when it is created, and when a
//!   statement reads a table the file of a database holds, written by
//!   another session or another tool;
//! - the name of the module is not checked by a `debug_assert`, which
//!   stopped the process on `USING CSV` in capitals (the name is compared
//!   in any case by SQLite, but given as written).
//! - `columns = N` with `header = yes` names the first N columns after the
//!   header, the others `cN`, where rusqlite failed with "no column
//!   specified";
//! - a parameter `flexible = no`, which refuses the rows of another width
//!   than the table (below);
//! - a tab written `\t` for `delimiter` and `quote`, which the reading of a
//!   TSV file from the navigator writes, where SQLite took a tab typed as
//!   it is.
//!
//! The alternative, a check of the text of `CREATE VIRTUAL TABLE` by Prisme
//! with the module of rusqlite as it is, left the tables kept in a file
//! unchecked (`docs/roadmaps/SQLITE.md`, decision 22).
//!
//! Parameters, each `name = value`, the value quoted or not:
//!
//! - `filename`: absolute path of the file, required;
//! - `header`: does the first row name the columns (`yes` / `no`, `on` /
//!   `off`, `true` / `false`, `1` / `0`; `no` by default)? Without it, the
//!   columns are `c0`, `c1`...;
//! - `columns`: number of columns, from 1;
//! - `schema`: a `CREATE TABLE` that names and types the columns (their
//!   values stay texts);
//! - `delimiter`: separator of the values, one byte (`,` by default), or
//!   `\t` for a tab;
//! - `quote`: quote of the values, one byte (`"` by default), `0` for none;
//! - `flexible`: are rows of another width than the table read (`yes` by
//!   default, as SQLite; same values as `header`)?
//!
//! Every value is a text, an empty one for an empty field; a UTF-8 BOM is
//! skipped. A value that is not UTF-8 fails the read. The width of the
//! table is `columns`, or the count of values of the first row (header
//! included). By default, the rows are read as the extension `csv` of
//! SQLite reads them (`ext/misc/csv.c`, `docs/reference/SQL-COMPARISON.md`,
//! section 6): a missing value is an empty text, a value beyond the width is
//! ignored, and a column a `schema` declares beyond the width is `NULL`.
//! With `flexible = no`, a row of another count of values than the first,
//! or a table wider than its rows, fails the read. The table is read-only.

use std::borrow::Cow;
use std::ffi::{CStr, CString, c_int};
use std::fs::File;
use std::marker::PhantomData;
use std::path::Path;

use rusqlite::types::Null;
use rusqlite::vtab::{
    Context, CreateVTab, Filters, IndexInfo, Module, VTab, VTabConfig, VTabConnection, VTabCursor,
    VTabKind, escape_double_quote, parameter, parse_boolean,
};
use rusqlite::{Connection, Error, Result, ffi};

use crate::files::Reach;

/// Name of the module.
const MODULE_NAME: &CStr = c"csv";

/// Registers the module `csv` on `connection`, its files limited to
/// `reach` when the source restricts them; `None`, every file.
///
/// # Errors
///
/// Fails if SQLite refuses the module.
pub(super) fn register(connection: &Connection, reach: Option<Reach>) -> Result<()> {
    const MODULE: Module<CsvTable> = Module::read_only_module();
    connection.create_module(MODULE_NAME, &MODULE, Some(reach))
}

/// Error of the module, with `message`.
fn module_error(message: impl Into<String>) -> Error {
    Error::ModuleError(message.into())
}

/// Error of the module for an error of the CSV reader.
fn csv_error(error: &csv::Error) -> Error {
    module_error(error.to_string())
}

/// A table of the module: its file and how it is read.
#[repr(C)]
struct CsvTable {
    /// Base class of SQLite. Must be first.
    base: ffi::sqlite3_vtab,
    /// Path of the CSV file.
    filename: String,
    /// Does its first row name the columns?
    has_headers: bool,
    /// Separator of the values.
    delimiter: u8,
    /// Quote of the values, 0 for none.
    quote: u8,
    /// Are rows of another width than the table read?
    flexible: bool,
    /// Width of the table: `columns`, or the count of values of the first
    /// row.
    width: usize,
    /// Where the first row of data starts.
    offset_first_row: csv::Position,
}

impl CsvTable {
    /// Reader of its file, from its start.
    fn reader(&self) -> Result<csv::Reader<File>> {
        csv::ReaderBuilder::new()
            .has_headers(self.has_headers)
            .delimiter(self.delimiter)
            .quote(self.quote)
            .flexible(self.flexible)
            .from_path(&self.filename)
            .map_err(|error| csv_error(&error))
    }

    /// The byte of a parameter of one character, or a tab written `\t`;
    /// `None` otherwise.
    fn parse_byte(arg: &str) -> Option<u8> {
        match arg {
            "\\t" => Some(b'\t'),
            _ if arg.len() == 1 => arg.bytes().next(),
            _ => None,
        }
    }
}

unsafe impl<'vtab> VTab<'vtab> for CsvTable {
    type Aux = Option<Reach>;
    type Cursor = CsvCursor<'vtab>;

    fn connect(
        db: &mut VTabConnection,
        aux: Option<&Option<Reach>>,
        _module_name: &[u8],
        _database_name: &[u8],
        _table_name: &[u8],
        args: &[&[u8]],
    ) -> Result<(Cow<'static, CStr>, Self)> {
        if args.is_empty() {
            return Err(module_error("no CSV file specified"));
        }
        let mut vtab = Self {
            base: ffi::sqlite3_vtab::default(),
            filename: String::new(),
            has_headers: false,
            delimiter: b',',
            quote: b'"',
            flexible: true,
            width: 0,
            offset_first_row: csv::Position::new(),
        };
        let mut schema = None;
        let mut n_col = None;

        for c_slice in args {
            let (param, value) = parameter(c_slice)?;
            let value = value.as_ref();
            match param {
                "filename" => {
                    if let Some(Some(reach)) = aux
                        && !reach.allows(Path::new(value))
                    {
                        return Err(module_error(format!(
                            "file '{value}' outside the allowed folders"
                        )));
                    }
                    if !Path::new(value).exists() {
                        return Err(module_error(format!("file '{value}' does not exist")));
                    }
                    value.clone_into(&mut vtab.filename);
                }
                "schema" => {
                    schema = Some(CString::new(value)?);
                }
                "columns" => match value.parse::<u16>() {
                    Ok(_) if n_col.is_some() => {
                        return Err(module_error("more than one 'columns' parameter"));
                    }
                    Ok(0) => return Err(module_error("must have at least one column")),
                    Ok(n) => n_col = Some(n),
                    Err(_) => {
                        return Err(module_error(format!(
                            "unrecognized argument to 'columns': {value}"
                        )));
                    }
                },
                "header" | "flexible" => match parse_boolean(value) {
                    Some(b) if param == "header" => vtab.has_headers = b,
                    Some(b) => vtab.flexible = b,
                    None => {
                        return Err(module_error(format!(
                            "unrecognized argument to '{param}': {value}"
                        )));
                    }
                },
                "delimiter" => match Self::parse_byte(value) {
                    Some(b) => vtab.delimiter = b,
                    None => {
                        return Err(module_error(format!(
                            "unrecognized argument to 'delimiter': {value}"
                        )));
                    }
                },
                "quote" => match Self::parse_byte(value) {
                    Some(b'0') => vtab.quote = 0,
                    Some(b) => vtab.quote = b,
                    None => {
                        return Err(module_error(format!(
                            "unrecognized argument to 'quote': {value}"
                        )));
                    }
                },
                _ => return Err(module_error(format!("unrecognized parameter '{param}'"))),
            }
        }

        if vtab.filename.is_empty() {
            return Err(module_error("no CSV file specified"));
        }

        // The names of the header, and the width of the first row.
        let mut reader = vtab.reader()?;
        let headers: Vec<String> = if vtab.has_headers {
            let headers = reader
                .headers()
                .map_err(|error| csv_error(&error))?
                .iter()
                .map(|header| escape_double_quote(header).into_owned())
                .collect();
            vtab.offset_first_row = reader.position().clone();
            headers
        } else {
            Vec::new()
        };
        vtab.width = match n_col {
            Some(n_col) => usize::from(n_col),
            None if vtab.has_headers => headers.len(),
            None => {
                let mut record = csv::ByteRecord::new();
                reader
                    .read_byte_record(&mut record)
                    .map_err(|error| csv_error(&error))?;
                record.len()
            }
        };
        let schema = match schema {
            Some(schema) => schema,
            None if vtab.width == 0 => return Err(module_error("no column specified")),
            None => {
                // The header names the columns; with `columns`, the first
                // ones, the others `cN`.
                let cols: Vec<String> = (0..vtab.width)
                    .map(|i| headers.get(i).cloned().unwrap_or_else(|| format!("c{i}")))
                    .collect();
                let columns: Vec<String> =
                    cols.iter().map(|col| format!("\"{col}\" TEXT")).collect();
                CString::new(format!("CREATE TABLE x({});", columns.join(", ")))?
            }
        };
        db.config(VTabConfig::DirectOnly)?;
        Ok((Cow::Owned(schema), vtab))
    }

    // Only a forward full scan of the table.
    fn best_index(&self, info: &mut IndexInfo) -> Result<bool> {
        info.set_estimated_cost(1_000_000.);
        Ok(true)
    }

    fn open(&mut self) -> Result<CsvCursor<'_>> {
        Ok(CsvCursor::new(self.reader()?))
    }
}

impl CreateVTab<'_> for CsvTable {
    const KIND: VTabKind = VTabKind::Default;
}

/// Cursor of a table of the module.
#[repr(C)]
struct CsvCursor<'vtab> {
    /// Base class of SQLite. Must be first.
    base: ffi::sqlite3_vtab_cursor,
    /// Reader of the file.
    reader: csv::Reader<File>,
    /// Number of the current row, its rowid.
    row_number: usize,
    /// Values of the current row.
    cols: csv::StringRecord,
    /// Is the file read to its end?
    eof: bool,
    /// The table read.
    phantom: PhantomData<&'vtab CsvTable>,
}

impl CsvCursor<'_> {
    /// Cursor on `reader`, before its first row.
    fn new<'vtab>(reader: csv::Reader<File>) -> CsvCursor<'vtab> {
        CsvCursor {
            base: ffi::sqlite3_vtab_cursor::default(),
            reader,
            row_number: 0,
            cols: csv::StringRecord::new(),
            eof: false,
            phantom: PhantomData,
        }
    }

    /// The table of the cursor.
    fn vtab(&self) -> &CsvTable {
        // SAFETY: SQLite sets `pVtab` to the table that opened the cursor,
        // which outlives it.
        unsafe { &*(self.base.pVtab as *const CsvTable) }
    }
}

unsafe impl VTabCursor for CsvCursor<'_> {
    // Only a full scan: `filter` goes back to the first row.
    fn filter(
        &mut self,
        _idx_num: c_int,
        _idx_str: Option<&str>,
        _args: &Filters<'_>,
    ) -> Result<()> {
        let offset_first_row = self.vtab().offset_first_row.clone();
        self.reader
            .seek(offset_first_row)
            .map_err(|error| csv_error(&error))?;
        self.row_number = 0;
        self.next()
    }

    fn next(&mut self) -> Result<()> {
        self.eof = self.reader.is_done();
        if self.eof {
            return Ok(());
        }
        self.eof = !self
            .reader
            .read_record(&mut self.cols)
            .map_err(|error| csv_error(&error))?;
        self.row_number += 1;
        Ok(())
    }

    fn eof(&self) -> bool {
        self.eof
    }

    fn column(&self, ctx: &mut Context, col: c_int) -> Result<()> {
        let vtab = self.vtab();
        if vtab.flexible {
            // As the extension of SQLite: an empty text up to the width,
            // `NULL` beyond.
            return match usize::try_from(col) {
                Ok(col) if col < vtab.width => ctx.set_result(self.cols.get(col).unwrap_or("")),
                _ => ctx.set_result(Null),
            };
        }
        let Some(value) = usize::try_from(col)
            .ok()
            .filter(|col| *col < self.cols.len())
            .map(|col| &self.cols[col])
        else {
            return if self.cols.is_empty() {
                ctx.set_result(Null)
            } else {
                Err(module_error(format!("column index out of bounds: {col}")))
            };
        };
        ctx.set_result(value)
    }

    fn rowid(&self) -> Result<i64> {
        Ok(i64::try_from(self.row_number).unwrap_or(i64::MAX))
    }
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use rusqlite::types::Value;
    use tempfile::TempDir;

    use super::*;

    /// A folder of CSV files, and a connection whose module `csv` reaches
    /// every file.
    struct Files {
        /// Folder of the files.
        folder: TempDir,
        /// Connection on a database of the folder.
        connection: Connection,
    }

    /// Column names and rows of a statement.
    type Read = (Vec<String>, Vec<Vec<Value>>);

    impl Files {
        /// An empty folder.
        fn new() -> Self {
            let folder = tempfile::tempdir().unwrap();
            let connection = Connection::open(folder.path().join("m.db")).unwrap();
            register(&connection, None).unwrap();
            Self { folder, connection }
        }

        /// Path of the file `name` of the folder, written with `bytes`.
        fn file(&self, name: &str, bytes: &[u8]) -> PathBuf {
            let path = self.folder.path().join(name);
            std::fs::write(&path, bytes).unwrap();
            path
        }

        /// Creates the table `temp.t` on the file `path`, with the
        /// parameters `parameters` after its name.
        fn create(&self, path: &Path, parameters: &str) -> Result<()> {
            self.connection
                .execute_batch("DROP TABLE IF EXISTS temp.t")?;
            self.connection.execute_batch(&format!(
                "CREATE VIRTUAL TABLE temp.t USING csv(filename = '{}'{parameters})",
                path.display().to_string().replace('\'', "''")
            ))
        }

        /// The table `temp.t` read from a file of `bytes` with the
        /// parameters `parameters`.
        fn read(&self, bytes: &[u8], parameters: &str) -> Result<Read> {
            let path = self.file("t.csv", bytes);
            self.create(&path, parameters)?;
            self.rows("SELECT * FROM temp.t")
        }

        /// The column names and the rows of `sql`.
        fn rows(&self, sql: &str) -> Result<Read> {
            let mut statement = self.connection.prepare(sql)?;
            let names = statement.column_names().map(String::from).collect();
            let count = statement.column_count();
            let rows = statement
                .query_map([], |row| (0..count).map(|i| row.get(i)).collect())?
                .collect::<Result<_>>()?;
            Ok((names, rows))
        }
    }

    /// Message of the error of `result`.
    fn error<T: std::fmt::Debug>(result: Result<T>) -> String {
        result.unwrap_err().to_string()
    }

    /// The texts `texts` as values.
    fn texts(texts: &[&str]) -> Vec<Value> {
        texts
            .iter()
            .map(|text| Value::Text((*text).to_string()))
            .collect()
    }

    /// The names `names`, owned.
    fn names(names: &[&str]) -> Vec<String> {
        names.iter().map(ToString::to_string).collect()
    }

    #[test]
    fn reads_every_value_as_text() {
        let files = Files::new();
        let (columns, rows) = files.read(b"a,b\n1,x\n2.5,\n", ", header = yes").unwrap();
        assert_eq!(columns, names(&["a", "b"]));
        assert_eq!(rows, [texts(&["1", "x"]), texts(&["2.5", ""])]);
        assert_eq!(
            files
                .rows("SELECT typeof(a), typeof(b) FROM temp.t")
                .unwrap()
                .1,
            [texts(&["text", "text"]), texts(&["text", "text"])]
        );
    }

    #[test]
    fn reads_the_line_endings_the_bom_and_utf8() {
        let files = Files::new();
        for bytes in [
            &b"a,b\r\n1,2\r\n"[..],
            b"\xEF\xBB\xBFa,b\n1,2\n",
            b"a,b\n1,2",
            b"a,b\n\n1,2\n\n",
        ] {
            assert_eq!(
                files.read(bytes, ", header = yes").unwrap(),
                (names(&["a", "b"]), vec![texts(&["1", "2"])]),
                "{bytes:?}"
            );
        }
        assert_eq!(
            files
                .read("nom\nété\n".as_bytes(), ", header = yes")
                .unwrap(),
            (names(&["nom"]), vec![texts(&["été"])])
        );
        // A header without rows.
        assert_eq!(
            files.read(b"a,b\n", ", header = yes").unwrap(),
            (names(&["a", "b"]), Vec::new())
        );
    }

    #[test]
    fn reads_quoted_values() {
        let files = Files::new();
        let (_, rows) = files
            .read(
                b"a,b\n\"1,5\",\"say \"\"hi\"\"\"\n\"two\nlines\",z\n",
                ", header = yes",
            )
            .unwrap();
        assert_eq!(
            rows,
            [texts(&["1,5", "say \"hi\""]), texts(&["two\nlines", "z"])]
        );
        // A quote in a name of the header.
        assert_eq!(
            files
                .read(b"\"x\"\"y\",b\n1,2\n", ", header = yes")
                .unwrap()
                .0,
            names(&["x\"y", "b"])
        );
    }

    #[test]
    fn names_its_columns_by_the_header_or_by_their_rank() {
        let files = Files::new();
        let file = b"a,b\n1,2\n";
        let named = (names(&["a", "b"]), vec![texts(&["1", "2"])]);
        let ranked = (
            names(&["c0", "c1"]),
            vec![texts(&["a", "b"]), texts(&["1", "2"])],
        );
        assert_eq!(files.read(file, "").unwrap(), ranked);
        for yes in ["yes", "YES", "on", "true", "1", "'yes'"] {
            assert_eq!(
                files.read(file, &format!(", header = {yes}")).unwrap(),
                named,
                "{yes}"
            );
        }
        for no in ["no", "Off", "false", "0"] {
            assert_eq!(
                files.read(file, &format!(", header = {no}")).unwrap(),
                ranked,
                "{no}"
            );
        }
        assert!(
            error(files.read(file, ", header = maybe"))
                .contains("unrecognized argument to 'header': maybe")
        );
    }

    #[test]
    fn takes_a_count_of_columns() {
        let files = Files::new();
        let file = b"a,b\n1,2\n";
        assert_eq!(
            files.read(file, ", columns = 2").unwrap(),
            (
                names(&["c0", "c1"]),
                vec![texts(&["a", "b"]), texts(&["1", "2"])]
            )
        );
        // With a header: its first names, the others by their rank.
        assert_eq!(
            files.read(file, ", columns = 1, header = yes").unwrap(),
            (names(&["a"]), vec![texts(&["1"])])
        );
        let path = files.file("t.csv", file);
        files.create(&path, ", columns = 3, header = yes").unwrap();
        assert_eq!(
            files.rows("SELECT * FROM temp.t LIMIT 0").unwrap().0,
            names(&["a", "b", "c2"])
        );
        // More columns than values: an empty text.
        assert_eq!(
            files.rows("SELECT * FROM temp.t").unwrap().1,
            [texts(&["1", "2", ""])]
        );
        for (columns, message) in [
            ("0", "must have at least one column"),
            ("x", "unrecognized argument to 'columns': x"),
            ("65536", "unrecognized argument to 'columns': 65536"),
            ("2, columns = 2", "more than one 'columns' parameter"),
        ] {
            assert!(
                error(files.read(file, &format!(", columns = {columns}"))).contains(message),
                "{columns}"
            );
        }
    }

    #[test]
    fn takes_a_schema_whose_values_stay_texts() {
        let files = Files::new();
        let schema = ", header = yes, schema = 'CREATE TABLE x(n INTEGER, s TEXT)'";
        assert_eq!(
            files.read(b"a,b\n1,x\n", schema).unwrap(),
            (names(&["n", "s"]), vec![texts(&["1", "x"])])
        );
        assert_eq!(
            files.rows("SELECT typeof(n), n + 1 FROM temp.t").unwrap().1,
            [vec![Value::Text("text".to_string()), Value::Integer(2)]]
        );
        assert!(
            files
                .read(b"a\n1\n", ", schema = 'CREATE TABLE x('")
                .is_err()
        );
    }

    #[test]
    fn takes_a_delimiter_and_a_quote() {
        let files = Files::new();
        let read = |file: &[u8], parameters: &str| {
            files
                .read(file, &format!(", header = yes{parameters}"))
                .unwrap()
        };
        // Without its delimiter, a file is read as one column.
        assert_eq!(
            read(b"a;b\n1;2\n", ""),
            (names(&["a;b"]), vec![texts(&["1;2"])])
        );
        let both = (names(&["a", "b"]), vec![texts(&["1", "2"])]);
        assert_eq!(read(b"a;b\n1;2\n", ", delimiter = ';'"), both);
        assert_eq!(read(b"a|b\n1|2\n", ", delimiter = |"), both);
        assert_eq!(read(b"a\tb\n1\t2\n", ", delimiter = '\t'"), both);
        assert_eq!(read(b"a\tb\n1\t2\n", r", delimiter = '\t'"), both);
        assert_eq!(
            read(b"a,b\n'1,5',x\n", ", quote = ''''"),
            (names(&["a", "b"]), vec![texts(&["1,5", "x"])])
        );
        // No quote: a quote is a character of the value.
        assert_eq!(
            read(b"a,b\n\"1\",x\n", ", quote = 0"),
            (names(&["a", "b"]), vec![texts(&["\"1\"", "x"])])
        );
        for (parameter, message) in [
            (
                "delimiter = ';;'",
                "unrecognized argument to 'delimiter': ;;",
            ),
            ("delimiter = ''", "unrecognized argument to 'delimiter': "),
            ("quote = 'ab'", "unrecognized argument to 'quote': ab"),
        ] {
            assert!(
                error(files.read(b"a\n1\n", &format!(", {parameter}"))).contains(message),
                "{parameter}"
            );
        }
    }

    #[test]
    fn reads_its_parameters_as_sqlite_writes_them() {
        let files = Files::new();
        let path = files.file("it's.csv", b"a\n1\n");
        let quoted = path.display().to_string().replace('\'', "''");
        for create in [
            format!("CREATE VIRTUAL TABLE temp.t USING csv(filename='{quoted}',header=yes)"),
            format!(
                "CREATE VIRTUAL TABLE temp.t USING CSV( filename = '{quoted}' , header = yes , )"
            ),
            format!("CREATE VIRTUAL TABLE temp.t USING Csv(filename = '{quoted}', header = yes)"),
            format!(
                "CREATE VIRTUAL TABLE temp.t USING csv(filename = \"{}\", header = yes)",
                path.display()
            ),
        ] {
            files
                .connection
                .execute_batch("DROP TABLE IF EXISTS temp.t")
                .unwrap();
            files.connection.execute_batch(&create).unwrap();
            assert_eq!(
                files.rows("SELECT a FROM temp.t").unwrap().1,
                [texts(&["1"])],
                "{create}"
            );
        }
        for (module, message) in [
            ("csv()", "no CSV file specified"),
            ("csv(header = yes)", "no CSV file specified"),
            ("csv(filename)", "illegal argument: 'filename'"),
            (
                "csv(\"filename\" = 'a.csv')",
                "unrecognized parameter '\"filename\"'",
            ),
            ("csv(data = 'a,b')", "unrecognized parameter 'data'"),
        ] {
            let sql = format!("CREATE VIRTUAL TABLE temp.u USING {module}");
            assert!(
                error(files.connection.execute_batch(&sql)).contains(message),
                "{module}"
            );
        }
    }

    #[test]
    fn reads_rows_of_another_width_as_sqlite_unless_strict() {
        let files = Files::new();
        let uneven = b"a,b\n1\n1,2,3\n";
        let read = (
            names(&["a", "b"]),
            vec![texts(&["1", ""]), texts(&["1", "2"])],
        );
        // By default, an empty text for a missing value, the others ignored.
        assert_eq!(files.read(uneven, ", header = yes").unwrap(), read);
        assert_eq!(
            files
                .rows("SELECT typeof(b), b IS NULL FROM temp.t LIMIT 1")
                .unwrap()
                .1,
            [vec![Value::Text("text".to_string()), Value::Integer(0)]]
        );
        for yes in ["yes", "on", "1"] {
            assert_eq!(
                files
                    .read(uneven, &format!(", header = yes, flexible = {yes}"))
                    .unwrap(),
                read,
                "{yes}"
            );
        }
        // Strict: the read fails.
        for no in ["no", "off", "0"] {
            assert!(
                error(files.read(uneven, &format!(", header = yes, flexible = {no}")))
                    .contains("found record with 1 fields"),
                "{no}"
            );
        }
        assert!(
            error(files.read(b"a,b\n1,2,3\n", ", header = yes, flexible = no"))
                .contains("found record with 3 fields")
        );
        assert!(
            error(files.read(uneven, ", flexible = maybe"))
                .contains("unrecognized argument to 'flexible': maybe")
        );
        // Without a header, the width is that of the first row.
        assert_eq!(
            files.read(b"a\n1,2\n", "").unwrap(),
            (names(&["c0"]), vec![texts(&["a"]), texts(&["1"])])
        );
        // `columns` wider or narrower than the rows.
        assert_eq!(
            files
                .read(b"a,b\n1,2\n", ", header = yes, columns = 3")
                .unwrap(),
            (names(&["a", "b", "c2"]), vec![texts(&["1", "2", ""])])
        );
        assert!(
            error(files.read(b"a,b\n1,2\n", ", header = yes, columns = 3, flexible = no"))
                .contains("column index out of bounds: 2")
        );
        assert_eq!(
            files
                .read(b"a,b\n1,2\n", ", header = yes, columns = 1")
                .unwrap(),
            (names(&["a"]), vec![texts(&["1"])])
        );
        // A column of the schema beyond the width: `NULL`, an error when
        // strict.
        let schema = ", header = yes, schema = 'CREATE TABLE x(a, b, c)'";
        assert_eq!(
            files.read(b"a,b\n1,2\n", schema).unwrap(),
            (
                names(&["a", "b", "c"]),
                vec![vec![
                    Value::Text("1".to_string()),
                    Value::Text("2".to_string()),
                    Value::Null
                ]]
            )
        );
        assert!(
            error(files.read(b"a,b\n1,2\n", &format!("{schema}, flexible = no")))
                .contains("column index out of bounds: 2")
        );
    }

    #[test]
    fn refuses_what_it_cannot_read() {
        let files = Files::new();
        let missing = files.folder.path().join("missing.csv");
        assert!(error(files.create(&missing, "")).contains("does not exist"));
        // A folder.
        assert!(files.create(files.folder.path(), "").is_err());
        assert!(error(files.read(b"", ", header = yes")).contains("no column specified"));
        // Two columns of one name.
        assert!(files.read(b"a,a\n1,2\n", ", header = yes").is_err());
        for (bytes, message) in [
            (&b"a,b\n1\n"[..], "found record with 1 fields"),
            (b"a,b\n1,2,3\n", "found record with 3 fields"),
            (b"a\n\xE9t\xE9\n", "invalid utf-8"),
        ] {
            assert!(
                error(files.read(bytes, ", header = yes, flexible = no")).contains(message),
                "{bytes:?}"
            );
        }
    }

    #[test]
    fn reads_its_rows_as_a_table_read_only() {
        let files = Files::new();
        files
            .read(b"a,b\n1,x\n2,y\n3,z\n", ", header = yes")
            .unwrap();
        let rows = |sql: &str| files.rows(sql).unwrap().1;
        let text = |text: &str| Value::Text(text.to_string());
        assert_eq!(
            rows("SELECT rowid, a FROM temp.t"),
            [
                vec![Value::Integer(1), text("1")],
                vec![Value::Integer(2), text("2")],
                vec![Value::Integer(3), text("3")],
            ]
        );
        assert_eq!(
            rows("SELECT count(*), sum(a) FROM temp.t"),
            [vec![Value::Integer(3), Value::Integer(6)]]
        );
        assert_eq!(rows("SELECT b FROM temp.t WHERE a = '2'"), [texts(&["y"])]);
        assert_eq!(
            rows("SELECT b FROM temp.t ORDER BY a DESC LIMIT 1"),
            [texts(&["z"])]
        );
        // Read twice in one statement.
        assert_eq!(
            rows("SELECT count(*) FROM temp.t x JOIN temp.t y ON x.a < y.a"),
            [vec![Value::Integer(3)]]
        );
        for write in [
            "INSERT INTO temp.t VALUES ('4', 'w')",
            "UPDATE temp.t SET a = '9'",
            "DELETE FROM temp.t",
        ] {
            assert!(
                error(files.connection.execute_batch(write)).contains("may not be modified"),
                "{write}"
            );
        }
    }

    #[test]
    fn keeps_a_table_in_the_file_of_its_database() {
        let files = Files::new();
        let path = files.file("kept.csv", b"a\n1\n");
        files
            .connection
            .execute_batch(&format!(
                "CREATE VIRTUAL TABLE main.kept USING csv(filename = '{}', header = yes)",
                path.display()
            ))
            .unwrap();
        let again = Connection::open(files.folder.path().join("m.db")).unwrap();
        // Without the module, the table cannot be read.
        assert!(
            error(again.execute_batch("SELECT * FROM main.kept")).contains("no such module: csv")
        );
        register(&again, None).unwrap();
        assert_eq!(
            again
                .query_row("SELECT a FROM main.kept", [], |row| row.get::<_, String>(0))
                .unwrap(),
            "1"
        );
        // Its file removed, the table fails, and is dropped.
        std::fs::remove_file(&path).unwrap();
        assert!(again.execute_batch("SELECT * FROM main.kept").is_err());
        again.execute_batch("DROP TABLE main.kept").unwrap();
    }

    #[test]
    fn reads_only_the_files_its_session_reaches() {
        let files = Files::new();
        let [allowed, other] = ["allowed", "other"].map(|name| {
            let path = files.folder.path().join(name);
            std::fs::create_dir(&path).unwrap();
            std::fs::write(path.join("t.csv"), "a\n1\n").unwrap();
            path
        });
        let database = files.folder.path().join("shop.db");
        let create = |table: &str, file: &Path| {
            format!(
                "CREATE VIRTUAL TABLE {table} USING csv(filename = '{}', header = yes)",
                file.display()
            )
        };

        // A table kept in the file, written without a restriction.
        let free = Connection::open(&database).unwrap();
        register(&free, None).unwrap();
        free.execute_batch(&create("main.far", &other.join("t.csv")))
            .unwrap();
        drop(free);

        let restricted = Connection::open(&database).unwrap();
        let reach = Reach {
            folders: vec![allowed.clone()],
            files: Vec::new(),
        };
        register(&restricted, Some(reach)).unwrap();
        let outside = "outside the allowed folders";
        // The kept table is checked as it opens: read, described or dropped.
        for sql in [
            "SELECT a FROM main.far",
            "PRAGMA table_info(far)",
            "DROP TABLE main.far",
        ] {
            assert!(
                error(restricted.execute_batch(sql)).contains(outside),
                "{sql}"
            );
        }
        for file in [
            other.join("t.csv"),
            allowed.join("..").join("other").join("t.csv"),
            PathBuf::from("t.csv"),
        ] {
            let refused = restricted.execute_batch(&create("temp.u", &file));
            assert!(error(refused).contains(outside), "{}", file.display());
        }
        restricted
            .execute_batch(&create("temp.v", &allowed.join("t.csv")))
            .unwrap();
        assert_eq!(
            restricted
                .query_row("SELECT a FROM temp.v", [], |row| row.get::<_, String>(0))
                .unwrap(),
            "1"
        );
    }
}
