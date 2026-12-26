//! Conversion of the columns of a result into the types of DuckDB, without
//! loss (`docs/roadmaps/NOTEBOOK.md`, section 6).
//!
//! Every connector gives its values as texts, in a column of a known type.
//! A conversion says the type of DuckDB that keeps the column, how to read
//! its texts, how to write them again, and what proves that nothing is
//! lost. The proof is made on every value as it is written (`Conversion::
//! read`): a column with one value DuckDB cannot keep, such as the date
//! `0000-00-00` of MySQL, goes back to `VARCHAR`, its texts as the server
//! gave them.
//!
//! What stays in `VARCHAR` from the start: the texts, the enumerations and
//! the sets, the geometries, the network addresses, the ranges, the variants,
//! and the lists, maps and structures of the engines other than DuckDB, whose
//! texts have their own syntax.

use crate::api::Engine;
use crate::columns::{Cell, ColumnTypeInfo, TypeFamily};
use crate::number_text;

/// Type that keeps any text as it is.
pub(super) const VARCHAR: &str = "VARCHAR";

/// Greatest number of digits of a `DECIMAL` of DuckDB.
const MAX_DIGITS: u32 = 38;

/// Greatest number of digits of a fraction of a second in `TIMESTAMP` and
/// `TIME`; beyond it, the types in nanoseconds.
const MICROSECONDS: u32 = 6;

/// How a column of a result is kept by DuckDB.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Conversion {
    /// Type of the column of DuckDB.
    pub(super) sql_type: String,
    /// How its values are written again as the engine wrote them.
    text: Text,
    /// What proves that a value is kept whole.
    proof: Proof,
}

/// Writing of a value of DuckDB as the engine it comes from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Text {
    /// As DuckDB writes it.
    Same,
    /// A fraction of a second of this many digits, zeros included.
    Fraction(u32),
    /// A decimal without the zeros that end its fraction.
    Trimmed,
    /// Bytes in hexadecimal after `0x`.
    Hexadecimal,
    /// A boolean of PostgreSQL: `t`, `f`.
    Letter,
    /// A boolean of SQLite: `1`, `0`.
    Digit,
    /// An interval of PostgreSQL, whose months are `mons`.
    Months,
    /// A floating-point number of this engine, in plain decimal.
    Float(Engine),
}

/// Proof that a value is kept whole.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Proof {
    /// It is written again exactly as it was read.
    SameText,
    /// It is the same number, but for the zeros that end its fraction: the
    /// scale is that of the column, not of the value.
    SameNumber,
    /// DuckDB reads it: a floating-point number is known by its shortest
    /// text, and an instant whatever the time zone it is written in.
    Readable,
}

impl Conversion {
    /// Conversion of a column of type `info` of `engine`.
    pub(super) fn of(engine: Engine, info: &ColumnTypeInfo) -> Self {
        let name = unwrapped(&info.name);
        let known = match (engine, info.family) {
            (Engine::Duckdb, _) => of_duckdb(name, info.family),
            (_, TypeFamily::Integer) => integer(engine, name),
            (_, TypeFamily::Decimal) => decimal(engine, name),
            (_, TypeFamily::Float) => Some(float(engine, name)),
            (_, TypeFamily::Boolean) => Some(boolean(engine)),
            (_, TypeFamily::Year) => Some(Self::exact("USMALLINT", Text::Same)),
            (_, TypeFamily::Date) => Some(Self::exact("DATE", Text::Same)),
            (_, TypeFamily::Time) => time(engine, name),
            (_, TypeFamily::Datetime) => datetime(engine, name),
            (Engine::Postgresql, TypeFamily::Interval) => {
                Some(Self::exact("INTERVAL", Text::Months))
            }
            (_, TypeFamily::Uuid) => Some(Self::exact("UUID", Text::Same)),
            (_, TypeFamily::Json) => Some(Self::exact("JSON", Text::Same)),
            (_, TypeFamily::Bit) => Some(Self::exact("BIT", Text::Same)),
            (_, TypeFamily::Binary) => Some(Self::exact("BLOB", Text::Hexadecimal)),
            _ => None,
        };
        known.unwrap_or_else(Self::text)
    }

    /// The texts themselves.
    pub(super) fn text() -> Self {
        Self::exact(VARCHAR, Text::Same)
    }

    /// A conversion into `sql_type`, whose texts come back as they were.
    fn exact(sql_type: impl Into<String>, text: Text) -> Self {
        Self {
            sql_type: sql_type.into(),
            text,
            proof: Proof::SameText,
        }
    }

    /// Does it keep the texts themselves?
    pub(super) fn is_text(&self) -> bool {
        self.sql_type == VARCHAR
    }

    /// Scale of a column whose type tells none, a `numeric` of PostgreSQL or
    /// a `NUMERIC` of SQLite: it follows the values.
    pub(super) fn open_scale(&self) -> Option<u32> {
        (self.proof == Proof::SameNumber)
            .then(|| digits(&self.sql_type))
            .flatten()
            .map(|(_, scale)| scale)
    }

    /// The conversion with a scale of `scale` digits, the texts beyond the
    /// digits of a `DECIMAL`.
    pub(super) fn with_scale(&self, scale: u32) -> Self {
        if scale > MAX_DIGITS {
            return Self::text();
        }
        Self {
            sql_type: format!("DECIMAL({MAX_DIGITS},{scale})"),
            ..self.clone()
        }
    }

    /// Expression of DuckDB of the value of the text `column`, NULL when it
    /// cannot be read.
    fn value(&self, column: &str) -> String {
        match self.text {
            Text::Hexadecimal => format!(
                "CASE WHEN regexp_full_match({column}, '0x([0-9A-F]{{2}})*') \
                 THEN unhex(substr({column}, 3)) END"
            ),
            _ => format!("TRY_CAST({column} AS {})", self.sql_type),
        }
    }

    /// Expression of DuckDB of the text of `value`, a value of the type of
    /// the column; `finish` then ends the writing.
    pub(super) fn written(&self, value: &str) -> String {
        let text = format!("CAST({value} AS VARCHAR)");
        match self.text {
            Text::Same | Text::Float(_) => text,
            Text::Fraction(count) => format!(
                "split_part({text}, '.', 1) || '.' || rpad(split_part({text}, '.', 2), {count}, '0')"
            ),
            Text::Trimmed => trimmed(&text),
            Text::Hexadecimal => format!("'0x' || hex({value})"),
            Text::Letter => format!("CASE {value} WHEN true THEN 't' WHEN false THEN 'f' END"),
            Text::Digit => format!("CASE {value} WHEN true THEN '1' WHEN false THEN '0' END"),
            Text::Months => {
                format!("replace(replace({text}, 'months', 'mons'), 'month', 'mon')")
            }
        }
    }

    /// Ends the writing of a cell read by `written`: a floating-point number
    /// in plain decimal, as its engine writes it.
    pub(super) fn finish(&self, cell: Cell) -> Cell {
        let Text::Float(engine) = self.text else {
            return cell;
        };
        cell.map(|text| match (engine, text.as_str()) {
            (Engine::Postgresql, "nan") => "NaN".to_string(),
            (Engine::Postgresql, "inf") => "Infinity".to_string(),
            (Engine::Postgresql, "-inf") => "-Infinity".to_string(),
            (Engine::Duckdb, _) => number_text::plain_decimal(&text).into_owned(),
            _ => {
                let plain = number_text::plain_decimal(&text);
                plain.strip_suffix(".0").unwrap_or(&plain).to_string()
            }
        })
    }

    /// Condition of DuckDB that the text `column`, which is not NULL, is kept
    /// whole.
    pub(super) fn kept(&self, column: &str) -> String {
        let value = self.value(column);
        match self.proof {
            Proof::SameText => format!("{} = {column}", self.written(&value)),
            Proof::SameNumber => format!(
                "{} = {}",
                trimmed(&format!("CAST({value} AS VARCHAR)")),
                trimmed(column)
            ),
            Proof::Readable => format!("{value} IS NOT NULL"),
        }
    }

    /// Expression of DuckDB of the value of the text `column`, that stops the
    /// statement at a value which would not be kept whole.
    pub(super) fn read(&self, column: &str) -> String {
        if self.is_text() {
            return column.to_string();
        }
        format!(
            "CASE WHEN {column} IS NULL THEN NULL WHEN {} THEN {} ELSE error('{NOT_KEPT}') END",
            self.kept(column),
            self.value(column)
        )
    }
}

/// Error of a statement that would lose a value (`Conversion::read`).
pub(super) const NOT_KEPT: &str = "prisme: value not kept whole";

/// Expression of the decimal `text` without the zeros that end its fraction.
fn trimmed(text: &str) -> String {
    format!("CASE WHEN contains({text}, '.') THEN rtrim(rtrim({text}, '0'), '.') ELSE {text} END")
}

/// Type `name` of ClickHouse out of what wraps it: `Nullable`,
/// `LowCardinality`, and the function of a `SimpleAggregateFunction`.
fn unwrapped(name: &str) -> &str {
    let inner = |prefix: &str| {
        name.strip_prefix(prefix)
            .and_then(|rest| rest.strip_suffix(')'))
    };
    if let Some(wrapped) = inner("Nullable(").or_else(|| inner("LowCardinality(")) {
        return unwrapped(wrapped);
    }
    match inner("SimpleAggregateFunction(").and_then(|arguments| arguments.split_once(", ")) {
        Some((_, wrapped)) => unwrapped(wrapped),
        None => name,
    }
}

/// Numbers between the parentheses of a type: digits and scale of a
/// `DECIMAL(10,2)`, the scale 0 when it is left out.
fn digits(name: &str) -> Option<(u32, u32)> {
    let (_, arguments) = name.split_once('(')?;
    let mut numbers = arguments
        .split(')')
        .next()?
        .split(',')
        .map(|number| number.trim().parse::<u32>());
    let precision = numbers.next()?.ok()?;
    match numbers.next() {
        Some(scale) => Some((precision, scale.ok()?)),
        None => Some((precision, 0)),
    }
}

/// First number between the parentheses of a type: digits of the fraction
/// of a `DATETIME(6)`, of a `DateTime64(3, 'UTC')`; 0 without any.
fn fraction(name: &str) -> u32 {
    name.split_once('(')
        .and_then(|(_, arguments)| arguments.split([',', ')']).next())
        .and_then(|count| count.trim().parse().ok())
        .unwrap_or(0)
}

/// Column of DuckDB itself: its own type, but for those whose text does not
/// tell the whole value (the member of a `UNION`, the type of a `VARIANT`).
fn of_duckdb(name: &str, family: TypeFamily) -> Option<Conversion> {
    let conversion = match family {
        TypeFamily::Float => float(Engine::Duckdb, name),
        TypeFamily::Binary => Conversion::exact("BLOB", Text::Hexadecimal),
        TypeFamily::Datetime if name.contains("TIME ZONE") || name.contains("TIMESTAMPTZ") => {
            Conversion {
                proof: Proof::Readable,
                ..Conversion::exact(name, Text::Same)
            }
        }
        TypeFamily::Text | TypeFamily::Geometry | TypeFamily::Other => return None,
        _ if ["UNION", "VARIANT", "GEOMETRY"]
            .iter()
            .any(|kept_apart| name.contains(kept_apart)) =>
        {
            return None;
        }
        _ => Conversion::exact(name, Text::Same),
    };
    Some(conversion)
}

/// Column of integers.
fn integer(engine: Engine, name: &str) -> Option<Conversion> {
    let sql_type = match engine {
        Engine::Mysql => {
            let signed = match name.split(['(', ' ']).next()? {
                "TINYINT" => "TINYINT",
                "SMALLINT" => "SMALLINT",
                "MEDIUMINT" | "INT" => "INTEGER",
                _ => "BIGINT",
            };
            if name.contains("UNSIGNED") {
                format!("U{signed}")
            } else {
                signed.to_string()
            }
        }
        Engine::Clickhouse => {
            let (unsigned, bits) = match name.strip_prefix("UInt") {
                Some(bits) => ("U", bits),
                None => ("", name.strip_prefix("Int")?),
            };
            match bits {
                "8" => format!("{unsigned}TINYINT"),
                "16" => format!("{unsigned}SMALLINT"),
                "32" => format!("{unsigned}INTEGER"),
                "64" => format!("{unsigned}BIGINT"),
                "128" => format!("{unsigned}HUGEINT"),
                _ => "BIGNUM".to_string(),
            }
        }
        Engine::Postgresql => match name {
            "smallint" => "SMALLINT".to_string(),
            "integer" => "INTEGER".to_string(),
            _ => "BIGINT".to_string(),
        },
        _ => "BIGINT".to_string(),
    };
    Some(Conversion::exact(sql_type, Text::Same))
}

/// Column of decimals. A type without a scale starts without fraction: the
/// writer widens it with the values.
fn decimal(engine: Engine, name: &str) -> Option<Conversion> {
    let text = match engine {
        Engine::Clickhouse | Engine::Sqlite => Text::Trimmed,
        _ => Text::Same,
    };
    // SQLite keeps no scale, whatever the type declares.
    let declared = if engine == Engine::Sqlite {
        None
    } else {
        digits(name)
    };
    Some(match declared {
        Some((_, scale)) if scale > MAX_DIGITS => return None,
        Some((precision, scale)) => Conversion::exact(
            format!("DECIMAL({},{scale})", precision.min(MAX_DIGITS)),
            text,
        ),
        None => Conversion {
            sql_type: format!("DECIMAL({MAX_DIGITS},0)"),
            text,
            proof: Proof::SameNumber,
        },
    })
}

/// Column of floating-point numbers.
fn float(engine: Engine, name: &str) -> Conversion {
    let single = match engine {
        Engine::Sqlite => false,
        Engine::Clickhouse => name != "Float64",
        Engine::Postgresql => name == "real",
        _ => name.starts_with("FLOAT"),
    };
    Conversion {
        sql_type: if single { "FLOAT" } else { "DOUBLE" }.to_string(),
        text: Text::Float(engine),
        proof: Proof::Readable,
    }
}

/// Column of booleans, as each engine writes them.
fn boolean(engine: Engine) -> Conversion {
    let text = match engine {
        Engine::Postgresql => Text::Letter,
        Engine::Sqlite => Text::Digit,
        _ => Text::Same,
    };
    Conversion::exact("BOOLEAN", text)
}

/// Does `engine` write every digit of the fraction its type declares?
fn writes_every_digit(engine: Engine) -> bool {
    matches!(engine, Engine::Mysql | Engine::Clickhouse)
}

/// Writing of a time of type `name` of `engine`.
fn fraction_text(engine: Engine, name: &str) -> Text {
    match fraction(name) {
        0 => Text::Same,
        count if writes_every_digit(engine) => Text::Fraction(count),
        _ => Text::Same,
    }
}

/// Column of times of the day. A time out of the day (`838:59:59` of MySQL)
/// sends the column back to its texts.
fn time(engine: Engine, name: &str) -> Option<Conversion> {
    let sql_type = if name.contains("with time zone") {
        "TIME WITH TIME ZONE"
    } else if fraction(name) > MICROSECONDS {
        "TIME_NS"
    } else {
        "TIME"
    };
    Some(Conversion::exact(sql_type, fraction_text(engine, name)))
}

/// Column of dates with a time. A `DateTime` of ClickHouse and a `TIMESTAMP`
/// of MySQL come as local times, without their time zone, and stay so.
fn datetime(engine: Engine, name: &str) -> Option<Conversion> {
    if name.contains("with time zone") {
        return Some(Conversion {
            proof: Proof::Readable,
            ..Conversion::exact("TIMESTAMP WITH TIME ZONE", Text::Same)
        });
    }
    let sql_type = if fraction(name) > MICROSECONDS {
        "TIMESTAMP_NS"
    } else {
        "TIMESTAMP"
    };
    Some(Conversion::exact(sql_type, fraction_text(engine, name)))
}
