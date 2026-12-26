//! Writing of the rows of a run into its table (`docs/roadmaps/NOTEBOOK.md`,
//! decision 12).
//!
//! The rows come by chunks, as texts. Each chunk goes into the table in one
//! statement, which reads it as a table of its own (`Statement::
//! add_collection`), converts it and proves every value (`Conversion::
//! read`). A value that would not be kept whole stops the statement, which
//! then has written nothing: its columns go back to their texts, or a
//! decimal takes a wider scale, and the chunk is written again.

use std::sync::Arc;

use duckdb_neo::DuckDBType;
use duckdb_neo::Parameters;
use duckdb_neo::column_data_collection::ColumnDataCollection;
use duckdb_neo::connection::Connection;
use duckdb_neo::data_chunk::DataChunk;
use duckdb_neo::logical_type::LogicalType;

use super::conversion::{Conversion, NOT_KEPT};
use super::{drop_table, in_transaction, name_of, path};
use crate::api::{ConnectorError, Engine};
use crate::columns::Cell;
use crate::duckdb::instances::Shared;
use crate::duckdb::values::texts;
use crate::quoting::{literal, quoted_name};
use crate::results::{ResultColumn, ResultTable};

/// Rows of a data chunk of DuckDB.
const VECTOR_ROWS: usize = 2048;

/// Name of the chunk in the statement that writes it.
const CHUNK: &str = "prisme_chunk";

/// Column of the table of a run.
struct Column {
    /// Its name in the table, quoted.
    name: String,
    /// How its values are kept.
    conversion: Conversion,
}

/// Table of a run, open to its rows.
pub struct ResultWriter {
    /// Connection of its own, so that two runs write at the same time.
    connection: Connection,
    /// Instance of the file, held open while the run writes; dropped after
    /// the connection.
    _instance: Arc<Shared>,
    /// Its table in a statement.
    table: String,
    /// Its columns, in the order of the result.
    columns: Vec<Column>,
    /// Statement that writes a chunk.
    insert: String,
}

impl ResultWriter {
    /// Creates `table` for the run `run_id`, in the place of the one a
    /// former run left.
    pub(super) fn start(
        instance: Arc<Shared>,
        table: &ResultTable,
        run_id: i64,
        engine: Engine,
        columns: &[ResultColumn],
    ) -> Result<Self, ConnectorError> {
        let connection = instance.instance.connect()?;
        let names = distinct_names(columns.iter().map(|column| column.name.as_str()));
        let columns = columns
            .iter()
            .zip(names)
            .map(|(column, name)| Column {
                name: quoted_name(&name),
                conversion: known(&connection, Conversion::of(engine, &column.type_info)),
            })
            .collect::<Vec<_>>();
        let definitions: Vec<String> = columns
            .iter()
            .map(|column| format!("{} {}", column.name, column.conversion.sql_type))
            .collect();
        in_transaction(&connection, |connection| {
            drop_table(connection, table)?;
            texts(
                connection,
                &format!("CREATE TABLE {} ({})", path(table), definitions.join(", ")),
                &[],
            )?;
            texts(
                connection,
                &format!(
                    "INSERT INTO prisme.result_tables (run_id, table_name) VALUES ({run_id}, {})",
                    literal(&name_of(table))
                ),
                &[],
            )?;
            Ok::<_, ConnectorError>(())
        })?;
        let mut writer = Self {
            connection,
            _instance: instance,
            table: path(table),
            columns,
            insert: String::new(),
        };
        writer.prepare();
        Ok(writer)
    }

    /// Writes `rows` after those already written.
    ///
    /// # Errors
    ///
    /// Fails if DuckDB cannot write them (disk full...): none of them is.
    pub fn write(&mut self, rows: &[Vec<Cell>]) -> Result<(), ConnectorError> {
        if rows.is_empty() {
            return Ok(());
        }
        self.widen(rows)?;
        match self.insert(rows) {
            Err(error) if error.message.contains(NOT_KEPT) => {
                self.back_to_texts(rows)?;
                Ok(self.insert(rows)?)
            }
            written => Ok(written?),
        }
    }

    /// Prepares the text of the statement that writes a chunk.
    fn prepare(&mut self) {
        let values: Vec<String> = self
            .columns
            .iter()
            .enumerate()
            .map(|(index, column)| column.conversion.read(&chunk_column(index)))
            .collect();
        self.insert = format!(
            "INSERT INTO {} SELECT {} FROM {CHUNK}",
            self.table,
            values.join(", ")
        );
    }

    /// Runs `sql` over `rows`, read as the table `CHUNK`, and gives the texts
    /// of its first row.
    fn over(&self, rows: &[Vec<Cell>], sql: &str) -> duckdb_neo::Result<Vec<Cell>> {
        let statement = self
            .connection
            .parse(sql)?
            .next()
            .ok_or_else(|| duckdb_neo::error::Error::invalid_input("empty statement"))??;
        let statement = statement.add_collection(
            collection(&self.connection, rows, self.columns.len())?,
            CHUNK,
        )?;
        let mut result = statement.query(&self.connection, Parameters::None)?;
        let mut first = Vec::new();
        while let Some(chunk) = result.next_chunk()? {
            if first.is_empty() && chunk.row_count()? > 0 {
                for index in 0..chunk.col_count() {
                    let value = chunk
                        .get_vector_at::<duckdb_neo::vector::Unknown>(index)?
                        .get_value_slow(0)?;
                    first.push(if value.is_null()? {
                        None
                    } else {
                        Some(value.dbg_string()?)
                    });
                }
            }
        }
        Ok(first)
    }

    /// Writes `rows` in one statement: all of them, or none.
    fn insert(&self, rows: &[Vec<Cell>]) -> duckdb_neo::Result<()> {
        self.over(rows, &self.insert).map(drop)
    }

    /// Gives each decimal without a declared scale the one `rows` need.
    fn widen(&mut self, rows: &[Vec<Cell>]) -> Result<(), ConnectorError> {
        for index in 0..self.columns.len() {
            let Some(scale) = self.columns[index].conversion.open_scale() else {
                continue;
            };
            let needed = rows
                .iter()
                .filter_map(|row| row[index].as_deref())
                .filter_map(|text| text.split_once('.'))
                .map(|(_, fraction)| u32::try_from(fraction.len()).unwrap_or(u32::MAX))
                .max()
                .unwrap_or(0);
            if needed > scale {
                let wider = self.columns[index].conversion.with_scale(needed);
                // The rows already written may have too many digits before
                // the point for the wider scale.
                if self.convert(index, wider).is_err() {
                    self.convert(index, Conversion::text())?;
                }
            }
        }
        Ok(())
    }

    /// Sends back to their texts the columns of which `rows` have a value
    /// that would not be kept whole.
    fn back_to_texts(&mut self, rows: &[Vec<Cell>]) -> Result<(), ConnectorError> {
        let kept: Vec<String> = (0..self.columns.len())
            .map(|index| {
                let column = chunk_column(index);
                let kept = self.columns[index].conversion.kept(&column);
                format!("bool_and({column} IS NULL OR coalesce({kept}, false))")
            })
            .collect();
        let kept = self.over(rows, &format!("SELECT {} FROM {CHUNK}", kept.join(", ")))?;
        for (index, kept) in kept.iter().enumerate() {
            if kept.as_deref() == Some("false") {
                self.convert(index, Conversion::text())?;
            }
        }
        Ok(())
    }

    /// Changes the type of the column `index` for that of `conversion`, the
    /// rows already written with it.
    fn convert(&mut self, index: usize, conversion: Conversion) -> Result<(), ConnectorError> {
        let column = &self.columns[index];
        let value = if conversion.is_text() {
            column.conversion.written(&column.name)
        } else {
            format!("CAST({} AS {})", column.name, conversion.sql_type)
        };
        texts(
            &self.connection,
            &format!(
                "ALTER TABLE {} ALTER COLUMN {} SET DATA TYPE {} USING {value}",
                self.table, column.name, conversion.sql_type
            ),
            &[],
        )?;
        self.columns[index].conversion = conversion;
        self.prepare();
        Ok(())
    }
}

/// Name of the column `index` of the chunk.
fn chunk_column(index: usize) -> String {
    format!("c{index}")
}

/// `conversion`, or the texts when DuckDB does not know its type: that of an
/// extension that is not loaded, or created by the user.
fn known(connection: &Connection, conversion: Conversion) -> Conversion {
    let sql = format!("SELECT CAST(NULL AS {})", conversion.sql_type);
    match texts(connection, &sql, &[]) {
        Ok(_) => conversion,
        Err(_) => Conversion::text(),
    }
}

/// `rows` as a collection of `count` columns of texts.
fn collection<'a>(
    connection: &'a Connection,
    rows: &[Vec<Cell>],
    count: usize,
) -> duckdb_neo::Result<ColumnDataCollection<'a>> {
    let types: Vec<LogicalType> = (0..count)
        .map(|_| String::logical_type(connection))
        .collect::<duckdb_neo::Result<_>>()?;
    let named: Vec<(LogicalType, String)> = types
        .iter()
        .enumerate()
        .map(|(index, logical)| (logical.clone(), chunk_column(index)))
        .collect();
    let mut appender = ColumnDataCollection::new(connection, named)?.to_append()?;
    for rows in rows.chunks(VECTOR_ROWS) {
        let mut chunk = DataChunk::create(connection, &types, true)?;
        for index in 0..count {
            let mut vector = chunk.get_vector_at_mut::<String>(index)?;
            vector.set_size(rows.len())?;
            let mut writer = vector.writer()?;
            for (row, cells) in rows.iter().enumerate() {
                writer.set_option(row, cells[index].as_deref())?;
            }
        }
        appender.append(&mut chunk)?;
    }
    Ok(appender.to_normal())
}

/// Names of the columns of a table from those of a result, which may be
/// empty or repeated: `id`, `id_1`, as DuckDB names them, and `column_3` for
/// the third column without a name. DuckDB ignores the case of a name.
fn distinct_names<'a>(names: impl Iterator<Item = &'a str>) -> Vec<String> {
    let mut taken = std::collections::HashSet::new();
    names
        .enumerate()
        .map(|(index, name)| {
            let base = if name.is_empty() {
                format!("column_{}", index + 1)
            } else {
                name.to_string()
            };
            let mut candidate = base.clone();
            let mut count = 0;
            while !taken.insert(candidate.to_lowercase()) {
                count += 1;
                candidate = format!("{base}_{count}");
            }
            candidate
        })
        .collect()
}
