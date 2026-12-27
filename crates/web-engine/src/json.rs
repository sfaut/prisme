//! JSON answers of the module: the shape of a computed table, a window of
//! it, positions of its columns, the distinct values of a column, the
//! errors. Written by hand: the module depends on the engine alone.

use std::fmt::Write as _;

use prisme_pivot::{Engine, Error, Label, Table, TextLengths, Value};
use prisme_store::{BlockError, NumberError};

/// Writes a text as a JSON string.
pub(crate) fn string(json: &mut String, text: &str) {
    json.push('"');
    for character in text.chars() {
        match character {
            '"' => json.push_str("\\\""),
            '\\' => json.push_str("\\\\"),
            '\n' => json.push_str("\\n"),
            '\r' => json.push_str("\\r"),
            '\t' => json.push_str("\\t"),
            control if control < ' ' => {
                let _ = write!(json, "\\u{:04x}", u32::from(control));
            }
            other => json.push(other),
        }
    }
    json.push('"');
}

/// Writes a cell: its text as a JSON string, `null` for NULL.
fn cell(json: &mut String, cell: Option<&str>) {
    match cell {
        Some(text) => string(json, text),
        None => json.push_str("null"),
    }
}

/// Writes the items of a list as a JSON array, each by `item`.
fn array<T>(
    json: &mut String,
    items: impl IntoIterator<Item = T>,
    mut item: impl FnMut(&mut String, T),
) {
    json.push('[');
    for (index, value) in items.into_iter().enumerate() {
        if index > 0 {
            json.push(',');
        }
        item(json, value);
    }
    json.push(']');
}

/// Writes the distinct values of a column, by code.
pub(crate) fn distinct(json: &mut String, values: &[Option<&str>]) {
    array(json, values, |json, &value| cell(json, value));
}

/// Writes what `grow` took in: the rows taken into account, and the columns
/// whose ranks given by the page were dropped.
pub(crate) fn grown(json: &mut String, rows: usize, dropped: &[usize]) {
    let _ = write!(json, r#"{{"rows":{rows},"dropped":"#);
    array(json, dropped, |json, &column| {
        let _ = write!(json, "{column}");
    });
    json.push('}');
}

/// Writes the shape of a computed table: its numbers of lines, of columns of
/// values, of levels on each axis, of finest groups and of rows taken into
/// account; `"unfilled":true` when the periods without a row are too many to be
/// shown.
pub(crate) fn shape(json: &mut String, table: &Table) {
    let _ = write!(
        json,
        r#"{{"lines":{},"columns":{},"rowLevels":{},"columnLevels":{},"groups":{},"rows":{}{}}}"#,
        table.line_count(),
        table.column_count(),
        table.row_levels(),
        table.column_levels(),
        table.finest_groups(),
        table.selected_rows(),
        if table.unfilled() {
            r#","unfilled":true"#
        } else {
            ""
        },
    );
}

/// Writes the lengths of the texts of the columns of values, in characters:
/// `{"values", "labels"}`, one number per column in each.
pub(crate) fn text_lengths(json: &mut String, lengths: &[TextLengths]) {
    json.push_str(r#"{"values":"#);
    array(json, lengths, |json, column| {
        let _ = write!(json, "{}", column.values);
    });
    json.push_str(r#","labels":"#);
    array(json, lengths, |json, column| {
        let _ = write!(json, "{}", column.label);
    });
    json.push('}');
}

/// Writes positions of columns of values, `null` for a column the table does
/// not show.
pub(crate) fn positions(json: &mut String, positions: &[Option<usize>]) {
    json.push('[');
    for (index, position) in positions.iter().enumerate() {
        if index > 0 {
            json.push(',');
        }
        match position {
            Some(position) => {
                let _ = write!(json, "{position}");
            }
            None => json.push_str("null"),
        }
    }
    json.push(']');
}

/// Writes a window of a table: the lines from `lines.start` to `lines.end`,
/// the columns of values from `columns.start` to `columns.end`, both bounded
/// by the table.
///
/// A line or a column of a period without a row also holds `"absent":true`.
///
/// - `lines`: `{"depth", "label", "path", "shared"}` of each line, depth 0 for
///   the grand total, `path` holding the value of each of its levels, `shared`
///   the number of levels it shares with the previous line;
/// - `columns`: `{"node", "path", "total", "measure"}` of each column, `path`
///   holding `[node, value]` per level;
/// - `cells`: one array per line, a value as a string, `null` for NULL,
///   `false` for an empty cell.
pub(crate) fn window(
    json: &mut String,
    engine: &Engine,
    table: &Table,
    lines: std::ops::Range<usize>,
    columns: std::ops::Range<usize>,
) {
    let lines = lines.start.min(table.line_count())..lines.end.min(table.line_count());
    let columns = columns.start.min(table.column_count())..columns.end.min(table.column_count());
    json.push_str(r#"{"lines":"#);
    array(json, lines.clone(), |json, index| {
        let line = table.line(engine, index);
        let _ = write!(json, r#"{{"depth":{},"label":"#, line.depth);
        match line.label {
            Label::Value(value) => cell(json, value),
            Label::Total => json.push_str("null"),
        }
        json.push_str(r#","path":"#);
        array(json, table.line_path(engine, index), |json, value| {
            cell(json, value)
        });
        let _ = write!(json, r#","shared":{}"#, line.shared);
        json.push_str(end(line.absent));
    });
    json.push_str(r#","columns":"#);
    array(json, columns.clone(), |json, index| {
        let header = table.header(engine, index);
        let _ = write!(json, r#"{{"node":{},"path":"#, header.node);
        array(json, &header.path, |json, &(node, value)| {
            let _ = write!(json, "[{node},");
            cell(json, value);
            json.push(']');
        });
        let _ = write!(json, r#","total":{},"measure":"#, header.total);
        match header.measure {
            Some(measure) => {
                let _ = write!(json, "{measure}");
            }
            None => json.push_str("null"),
        }
        json.push_str(end(header.absent));
    });
    json.push_str(r#","cells":"#);
    array(json, lines, |json, line| {
        array(json, columns.clone(), |json, column| {
            match table.value(line, column) {
                Value::Empty => json.push_str("false"),
                value => cell(json, value.text(engine).as_deref()),
            }
        });
    });
    json.push('}');
}

/// End of a line or of a column, marked when it is that of a period without a row.
fn end(absent: bool) -> &'static str {
    if absent { r#","absent":true}"# } else { "}" }
}

/// Writes an error of the engine: `{"error": {"kind", …}}`.
pub(crate) fn error(json: &mut String, error: &Error) {
    json.push_str(r#"{"error":"#);
    let _ = match error {
        Error::UnknownColumn(column) => {
            write!(json, r#"{{"kind":"unknown_column","column":{column}}}"#)
        }
        Error::UnknownRow(row) => write!(json, r#"{{"kind":"unknown_row","row":{row}}}"#),
        Error::Ranks(column) => write!(json, r#"{{"kind":"ranks","column":{column}}}"#),
        Error::NotNumeric { measure } => {
            write!(json, r#"{{"kind":"not_numeric","measure":{measure}}}"#)
        }
        Error::Number { column, error } => {
            let (kind, row) = match error {
                NumberError::Invalid { row } => ("invalid_number", row),
                NumberError::TooLarge { row } => ("too_large", row),
            };
            write!(json, r#"{{"kind":"{kind}","column":{column},"row":{row}}}"#)
        }
        Error::Overflow { measure } => write!(json, r#"{{"kind":"overflow","measure":{measure}}}"#),
        Error::Share { measure } => write!(json, r#"{{"kind":"share","measure":{measure}}}"#),
        Error::FilterNotNumeric { filter } => {
            write!(json, r#"{{"kind":"filter_not_numeric","filter":{filter}}}"#)
        }
        Error::FilterOverflow { filter } => {
            write!(json, r#"{{"kind":"filter_overflow","filter":{filter}}}"#)
        }
        Error::FilterOperand { filter } => {
            write!(json, r#"{{"kind":"filter_operand","filter":{filter}}}"#)
        }
        Error::ClassesNotNumeric { column } => {
            write!(
                json,
                r#"{{"kind":"classes_not_numeric","column":{column}}}"#
            )
        }
        Error::Classes { column } => write!(json, r#"{{"kind":"classes","column":{column}}}"#),
        Error::InvalidDate { column, row } => {
            write!(
                json,
                r#"{{"kind":"invalid_date","column":{column},"row":{row}}}"#
            )
        }
    };
    json.push('}');
}

/// Writes an error of the module itself: a call out of order, a block of
/// cells refused.
pub(crate) fn state_error(json: &mut String, kind: &str, block: Option<&BlockError>) {
    let _ = write!(json, r#"{{"error":{{"kind":"{kind}""#);
    if let Some(block) = block {
        json.push_str(r#","detail":"#);
        string(json, &block.to_string());
    }
    json.push_str("}}");
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn strings_are_escaped() {
        let mut json = String::new();
        string(&mut json, "a\"b\\c\nd\u{1}é");
        assert_eq!(json, r#""a\"b\\c\nd\u0001é""#);
    }

    #[test]
    fn the_errors_of_a_filter_give_its_index() {
        for (refusal, expected) in [
            (
                Error::FilterNotNumeric { filter: 1 },
                r#"{"error":{"kind":"filter_not_numeric","filter":1}}"#,
            ),
            (
                Error::FilterOverflow { filter: 2 },
                r#"{"error":{"kind":"filter_overflow","filter":2}}"#,
            ),
            (
                Error::FilterOperand { filter: 3 },
                r#"{"error":{"kind":"filter_operand","filter":3}}"#,
            ),
        ] {
            let mut json = String::new();
            error(&mut json, &refusal);
            assert_eq!(json, expected);
        }
    }

    #[test]
    fn a_cell_outside_of_the_calendar_gives_its_column_and_its_row() {
        let mut json = String::new();
        error(&mut json, &Error::InvalidDate { column: 2, row: 7 });
        assert_eq!(
            json,
            r#"{"error":{"kind":"invalid_date","column":2,"row":7}}"#
        );
    }
}
