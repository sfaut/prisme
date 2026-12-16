//! Values of a MySQL or MariaDB result as Prisme shows them, and the type of
//! its columns, as the interface shows it in the grid's header.
//!
//! The type comes from the metadata the server sends with the result: type
//! code, flags (`UNSIGNED`, `ENUM`, `SET`), length, number of decimals and
//! character set. It is the type of the *result*, which does not always tell
//! everything about the type declared in the table:
//!
//! - `BOOLEAN` arrives as `TINYINT(1)`;
//! - MariaDB's JSON arrives as `LONGTEXT`;
//! - `ENUM` and `SET` are recognised by a flag, without their values;
//! - a computed expression (`COUNT(*)`, `CONCAT(...)`) has the type chosen by
//!   the server.
//!
//! The length of a text arrives in bytes, in the character set of the
//! connection's results: it is brought back to characters for the known sets
//! (`charset_max_bytes`). For another set, the length is left out rather than
//! guessed.
//!
//! The same metadata name the column of a table a result column reads, and
//! tell whether it belongs to the primary key of that table (`origin`). A
//! foreign key has no flag of its own: it shares `MULTIPLE_KEY_FLAG` with any
//! other index, and only the catalog tells it (`catalog.rs`).

use mysql_async::Value;
use mysql_async::consts::{ColumnFlags, ColumnType};

use crate::columns::{Cell, ColumnOrigin, ColumnTypeInfo, TypeFamily, bits, hex, text_or_hex};
use crate::number_text;

/// Origin of a result column, from its metadata: none without a table.
pub(super) fn origin(
    schema: &str,
    table: &str,
    column: &str,
    flags: ColumnFlags,
) -> Option<ColumnOrigin> {
    (!table.is_empty()).then(|| ColumnOrigin {
        schema: schema.to_string(),
        table: table.to_string(),
        column: column.to_string(),
        primary_key: flags.contains(ColumnFlags::PRI_KEY_FLAG),
    })
}

/// Collation of the `binary` character set: a byte string.
const BINARY_COLLATION: u16 = 63;

/// "Not fixed" number of decimals sent by the server (expression whose
/// precision is unknown).
const NOT_FIXED_DEC: u8 = 31;

/// Describes the type of a column from its result metadata.
///
/// `length` is the announced length (in bytes for a text), `charset` the
/// collation id of the results.
pub(super) fn describe(
    column_type: ColumnType,
    flags: ColumnFlags,
    length: u32,
    decimals: u8,
    charset: u16,
) -> ColumnTypeInfo {
    let unsigned = flags.contains(ColumnFlags::UNSIGNED_FLAG);
    let binary = charset == BINARY_COLLATION;
    let (family, name) = if flags.contains(ColumnFlags::ENUM_FLAG) {
        (TypeFamily::Enum, "ENUM".to_string())
    } else if flags.contains(ColumnFlags::SET_FLAG) {
        (TypeFamily::Set, "SET".to_string())
    } else {
        match column_type {
            ColumnType::MYSQL_TYPE_TINY if length == 1 => {
                (TypeFamily::Integer, numeric("TINYINT(1)", unsigned))
            }
            ColumnType::MYSQL_TYPE_TINY => (TypeFamily::Integer, numeric("TINYINT", unsigned)),
            ColumnType::MYSQL_TYPE_SHORT => (TypeFamily::Integer, numeric("SMALLINT", unsigned)),
            ColumnType::MYSQL_TYPE_INT24 => (TypeFamily::Integer, numeric("MEDIUMINT", unsigned)),
            ColumnType::MYSQL_TYPE_LONG => (TypeFamily::Integer, numeric("INT", unsigned)),
            ColumnType::MYSQL_TYPE_LONGLONG => (TypeFamily::Integer, numeric("BIGINT", unsigned)),
            ColumnType::MYSQL_TYPE_DECIMAL | ColumnType::MYSQL_TYPE_NEWDECIMAL => {
                (TypeFamily::Decimal, decimal(length, decimals, unsigned))
            }
            ColumnType::MYSQL_TYPE_FLOAT => (TypeFamily::Float, numeric("FLOAT", unsigned)),
            ColumnType::MYSQL_TYPE_DOUBLE => (TypeFamily::Float, numeric("DOUBLE", unsigned)),
            ColumnType::MYSQL_TYPE_YEAR => (TypeFamily::Year, "YEAR".to_string()),
            ColumnType::MYSQL_TYPE_DATE | ColumnType::MYSQL_TYPE_NEWDATE => {
                (TypeFamily::Date, "DATE".to_string())
            }
            ColumnType::MYSQL_TYPE_TIME | ColumnType::MYSQL_TYPE_TIME2 => {
                (TypeFamily::Time, with_fraction("TIME", decimals))
            }
            ColumnType::MYSQL_TYPE_DATETIME | ColumnType::MYSQL_TYPE_DATETIME2 => {
                (TypeFamily::Datetime, with_fraction("DATETIME", decimals))
            }
            ColumnType::MYSQL_TYPE_TIMESTAMP | ColumnType::MYSQL_TYPE_TIMESTAMP2 => {
                (TypeFamily::Datetime, with_fraction("TIMESTAMP", decimals))
            }
            ColumnType::MYSQL_TYPE_BIT => (TypeFamily::Bit, format!("BIT({length})")),
            ColumnType::MYSQL_TYPE_JSON => (TypeFamily::Json, "JSON".to_string()),
            ColumnType::MYSQL_TYPE_ENUM => (TypeFamily::Enum, "ENUM".to_string()),
            ColumnType::MYSQL_TYPE_SET => (TypeFamily::Set, "SET".to_string()),
            ColumnType::MYSQL_TYPE_GEOMETRY => (TypeFamily::Geometry, "GEOMETRY".to_string()),
            ColumnType::MYSQL_TYPE_STRING if binary => {
                (TypeFamily::Binary, sized("BINARY", Some(length)))
            }
            ColumnType::MYSQL_TYPE_STRING => {
                (TypeFamily::Text, sized("CHAR", characters(length, charset)))
            }
            ColumnType::MYSQL_TYPE_VAR_STRING | ColumnType::MYSQL_TYPE_VARCHAR if binary => {
                (TypeFamily::Binary, sized("VARBINARY", Some(length)))
            }
            ColumnType::MYSQL_TYPE_VAR_STRING | ColumnType::MYSQL_TYPE_VARCHAR => (
                TypeFamily::Text,
                sized("VARCHAR", characters(length, charset)),
            ),
            ColumnType::MYSQL_TYPE_TINY_BLOB
            | ColumnType::MYSQL_TYPE_MEDIUM_BLOB
            | ColumnType::MYSQL_TYPE_LONG_BLOB
            | ColumnType::MYSQL_TYPE_BLOB => large_object(length, charset),
            // A vector of 4-byte floats: its length is in bytes.
            ColumnType::MYSQL_TYPE_VECTOR => (TypeFamily::List, format!("VECTOR({})", length / 4)),
            ColumnType::MYSQL_TYPE_NULL => (TypeFamily::Other, "NULL".to_string()),
            _ => (TypeFamily::Other, "?".to_string()),
        }
    };
    ColumnTypeInfo {
        family,
        name,
        origin: None,
    }
}

/// Name of a numeric type, followed by `UNSIGNED` when relevant.
fn numeric(name: &str, unsigned: bool) -> String {
    if unsigned {
        format!("{name} UNSIGNED")
    } else {
        name.to_string()
    }
}

/// `DECIMAL(precision,scale)`. The announced length counts the decimal point
/// (if there are decimals) and the sign (except `UNSIGNED`).
fn decimal(length: u32, scale: u8, unsigned: bool) -> String {
    let precision = length
        .saturating_sub(u32::from(scale > 0))
        .saturating_sub(u32::from(!unsigned));
    numeric(&format!("DECIMAL({precision},{scale})"), unsigned)
}

/// Name of a temporal type, with its fractions of a second if it has any.
fn with_fraction(name: &str, decimals: u8) -> String {
    if decimals == 0 || decimals >= NOT_FIXED_DEC {
        name.to_string()
    } else {
        format!("{name}({decimals})")
    }
}

/// Name of a type with its length between parentheses, if it is known.
fn sized(name: &str, length: Option<u32>) -> String {
    match length {
        Some(length) => format!("{name}({length})"),
        None => name.to_string(),
    }
}

/// `TINYTEXT` to `LONGTEXT`, or `TINYBLOB` to `LONGBLOB` for the `binary`
/// set, from the maximum length brought back to characters.
fn large_object(length: u32, charset: u16) -> (TypeFamily, String) {
    let (family, suffix) = if charset == BINARY_COLLATION {
        (TypeFamily::Binary, "BLOB")
    } else {
        (TypeFamily::Text, "TEXT")
    };
    let Some(characters) = characters(length, charset) else {
        return (family, suffix.to_string());
    };
    let prefix = match characters {
        0..=255 => "TINY",
        256..=65_535 => "",
        65_536..=16_777_215 => "MEDIUM",
        _ => "LONG",
    };
    (family, format!("{prefix}{suffix}"))
}

/// Length of a text in characters, from its length in bytes; `None` for an
/// unknown character set.
fn characters(bytes: u32, charset: u16) -> Option<u32> {
    charset_max_bytes(charset).map(|max| bytes / max)
}

/// Maximum number of bytes per character of the common character sets, from
/// the collation id; `None` for the others.
fn charset_max_bytes(collation: u16) -> Option<u32> {
    match collation {
        // utf8mb4: utf8mb4_general_ci, _bin, Unicode and 0900 collations of MySQL 8.
        45 | 46 | 224..=247 | 255..=323 => Some(4),
        // utf8mb3 (utf8 before MySQL 8).
        33 | 76 | 83 | 192..=215 | 223 => Some(3),
        // binary, latin1, ascii.
        63 | 5 | 8 | 15 | 31 | 47..=49 | 94 | 11 | 65 => Some(1),
        _ => None,
    }
}

/// How the values of a column are written, from the family of its type
/// (`crate::columns`): the text protocol sends every value as bytes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum CellForm {
    /// Text, as it is (hexadecimal if it is not UTF-8).
    Text,
    /// Floating-point number, which the server may write in scientific
    /// notation (`1e20`): shown in plain decimal (`number_text`).
    Float,
    /// Byte string (`BINARY`, `VARBINARY`, `BLOB`, `0x…` and `0b…`
    /// literals) or geometry: always in hexadecimal, even when the bytes
    /// read as UTF-8.
    Bytes,
    /// Bit field of so many bits, sent in big-endian bytes.
    Bits(usize),
    /// Vector (MySQL): 4-byte floats, the least significant byte first.
    Vector,
}

/// Form of the values of a result column, from its metadata: a byte string
/// is told by its character set `binary`, as `describe` does, never by the
/// flag `BINARY`, which a text of a binary collation also carries
/// (`docs/SQL-COMPARISON.md`, section 3.21).
pub(super) fn form(column: &mysql_async::Column) -> CellForm {
    let length = column.column_length();
    let info = describe(
        column.column_type(),
        column.flags(),
        length,
        column.decimals(),
        column.character_set(),
    );
    match info.family {
        TypeFamily::Binary | TypeFamily::Geometry => CellForm::Bytes,
        TypeFamily::Bit => CellForm::Bits(length as usize),
        TypeFamily::Float => CellForm::Float,
        TypeFamily::List => CellForm::Vector,
        _ => CellForm::Text,
    }
}

/// Converts a driver value of a column of form `form` to text, or `None` for
/// NULL.
pub(super) fn cell(value: Value, form: CellForm) -> Cell {
    match value {
        Value::NULL => None,
        Value::Bytes(bytes) => Some(match form {
            CellForm::Text => text_or_hex(bytes),
            CellForm::Float => number_text::plain_decimal(&text_or_hex(bytes)).into_owned(),
            CellForm::Bytes => hex(&bytes),
            CellForm::Bits(width) => bits(&bytes, width),
            CellForm::Vector => vector(&bytes),
        }),
        Value::Int(number) => Some(number.to_string()),
        Value::UInt(number) => Some(number.to_string()),
        Value::Float(number) => Some(number_text::float(f64::from(number))),
        Value::Double(number) => Some(number_text::float(number)),
        Value::Date(year, month, day, hour, minute, second, micro) => Some(format!(
            "{year:04}-{month:02}-{day:02} {hour:02}:{minute:02}:{second:02}.{micro:06}"
        )),
        Value::Time(negative, days, hours, minutes, seconds, micro) => {
            let sign = if negative { "-" } else { "" };
            let hours = u32::from(hours) + days * 24;
            Some(format!(
                "{sign}{hours:02}:{minutes:02}:{seconds:02}.{micro:06}"
            ))
        }
    }
}

/// Text of a vector, as a list of DuckDB: `[1, 2.5, -3.1]`, each float
/// with the fewest digits that read back the same `FLOAT`, in plain
/// decimal; bytes that are not whole floats in hexadecimal.
fn vector(bytes: &[u8]) -> String {
    if !bytes.len().is_multiple_of(4) {
        return hex(bytes);
    }
    let floats: Vec<String> = bytes
        .chunks_exact(4)
        .map(|chunk| {
            // `Display` of an `f32` is in plain decimal, its shortest form.
            f32::from_le_bytes([chunk[0], chunk[1], chunk[2], chunk[3]]).to_string()
        })
        .collect();
    format!("[{}]", floats.join(", "))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// utf8mb4_general_ci collation, that of Prisme's results.
    const UTF8MB4: u16 = 45;

    fn name(
        column_type: ColumnType,
        flags: ColumnFlags,
        length: u32,
        decimals: u8,
        charset: u16,
    ) -> String {
        describe(column_type, flags, length, decimals, charset).name
    }

    #[test]
    fn names_numbers() {
        let none = ColumnFlags::empty();
        assert_eq!(name(ColumnType::MYSQL_TYPE_LONG, none, 11, 0, 63), "INT");
        assert_eq!(
            name(
                ColumnType::MYSQL_TYPE_LONGLONG,
                ColumnFlags::UNSIGNED_FLAG,
                20,
                0,
                63
            ),
            "BIGINT UNSIGNED"
        );
        assert_eq!(
            name(ColumnType::MYSQL_TYPE_TINY, none, 1, 0, 63),
            "TINYINT(1)"
        );
        // Signed DECIMAL(10,2): 10 digits, the decimal point and the sign.
        assert_eq!(
            name(ColumnType::MYSQL_TYPE_NEWDECIMAL, none, 12, 2, 63),
            "DECIMAL(10,2)"
        );
        assert_eq!(
            name(
                ColumnType::MYSQL_TYPE_NEWDECIMAL,
                ColumnFlags::UNSIGNED_FLAG,
                5,
                0,
                63
            ),
            "DECIMAL(5,0) UNSIGNED"
        );
    }

    #[test]
    fn names_texts_in_characters() {
        let none = ColumnFlags::empty();
        assert_eq!(
            name(ColumnType::MYSQL_TYPE_VAR_STRING, none, 80, 0, UTF8MB4),
            "VARCHAR(20)"
        );
        assert_eq!(
            name(ColumnType::MYSQL_TYPE_STRING, none, 12, 0, 33),
            "CHAR(4)"
        );
        assert_eq!(
            name(ColumnType::MYSQL_TYPE_VAR_STRING, none, 16, 0, 63),
            "VARBINARY(16)"
        );
        assert_eq!(
            name(ColumnType::MYSQL_TYPE_BLOB, none, 262_140, 0, UTF8MB4),
            "TEXT"
        );
        assert_eq!(
            name(ColumnType::MYSQL_TYPE_BLOB, none, u32::MAX, 0, UTF8MB4),
            "LONGTEXT"
        );
        assert_eq!(
            name(ColumnType::MYSQL_TYPE_BLOB, none, 255, 0, 63),
            "TINYBLOB"
        );
        // Unknown character set: the length is left out.
        assert_eq!(
            name(ColumnType::MYSQL_TYPE_VAR_STRING, none, 80, 0, 2000),
            "VARCHAR"
        );
    }

    #[test]
    fn names_temporal_types_and_flags() {
        let none = ColumnFlags::empty();
        assert_eq!(
            name(ColumnType::MYSQL_TYPE_DATETIME, none, 26, 6, 63),
            "DATETIME(6)"
        );
        assert_eq!(
            name(ColumnType::MYSQL_TYPE_TIMESTAMP, none, 19, 0, 63),
            "TIMESTAMP"
        );
        assert_eq!(
            name(ColumnType::MYSQL_TYPE_TIME, none, 10, NOT_FIXED_DEC, 63),
            "TIME"
        );
        let enumeration = describe(
            ColumnType::MYSQL_TYPE_STRING,
            ColumnFlags::ENUM_FLAG,
            4,
            0,
            UTF8MB4,
        );
        assert_eq!(
            (enumeration.family, enumeration.name.as_str()),
            (TypeFamily::Enum, "ENUM")
        );
        assert_eq!(
            describe(ColumnType::MYSQL_TYPE_DATE, none, 10, 0, 63).family,
            TypeFamily::Date
        );
    }

    /// Text of `bytes` in a column of form `form`.
    fn text(bytes: &[u8], form: CellForm) -> Option<String> {
        cell(Value::Bytes(bytes.to_vec()), form)
    }

    #[test]
    fn converts_cells_to_text() {
        assert_eq!(cell(Value::NULL, CellForm::Text), None);
        assert_eq!(cell(Value::NULL, CellForm::Bits(1)), None);
        assert_eq!(text("clé €".as_bytes(), CellForm::Text).unwrap(), "clé €");
        // A text that is not UTF-8.
        assert_eq!(
            text(&[0xFF, 0x00, 0x1A], CellForm::Text).unwrap(),
            "0xFF001A"
        );
        assert_eq!(
            text(b"1e20", CellForm::Float).unwrap(),
            "100000000000000000000"
        );
        assert_eq!(
            cell(Value::UInt(u64::MAX), CellForm::Text),
            Some("18446744073709551615".to_string())
        );
        assert_eq!(
            cell(Value::Date(2026, 10, 12, 9, 5, 0, 120), CellForm::Text),
            Some("2026-10-12 09:05:00.000120".to_string())
        );
        assert_eq!(
            cell(Value::Time(true, 1, 2, 3, 4, 0), CellForm::Text),
            Some("-26:03:04.000000".to_string())
        );
    }

    /// Form of a column of these metadata.
    fn form_of(column_type: ColumnType, flags: ColumnFlags, length: u32, charset: u16) -> CellForm {
        form(
            &mysql_async::Column::new(column_type)
                .with_flags(flags)
                .with_column_length(length)
                .with_character_set(charset),
        )
    }

    #[test]
    fn tells_the_form_of_a_column_by_its_character_set() {
        let binary = ColumnFlags::BINARY_FLAG;
        // Metadata measured on the six servers (`docs/SQL-COMPARISON.md`,
        // section 3.21).
        assert_eq!(
            form_of(
                ColumnType::MYSQL_TYPE_VAR_STRING,
                binary,
                1,
                BINARY_COLLATION
            ),
            CellForm::Bytes
        );
        assert_eq!(
            form_of(
                ColumnType::MYSQL_TYPE_BLOB,
                binary,
                65_535,
                BINARY_COLLATION
            ),
            CellForm::Bytes
        );
        assert_eq!(
            form_of(
                ColumnType::MYSQL_TYPE_BIT,
                ColumnFlags::UNSIGNED_FLAG,
                8,
                BINARY_COLLATION
            ),
            CellForm::Bits(8)
        );
        // A text of a binary collation (`utf8mb4_bin`) carries the flag
        // `BINARY` and the collation of the connection, or its own (46).
        for charset in [255, UTF8MB4, 46] {
            assert_eq!(
                form_of(ColumnType::MYSQL_TYPE_VAR_STRING, binary, 20, charset),
                CellForm::Text
            );
        }
        assert_eq!(
            form_of(
                ColumnType::MYSQL_TYPE_DOUBLE,
                ColumnFlags::empty(),
                22,
                BINARY_COLLATION
            ),
            CellForm::Float
        );
        assert_eq!(
            form_of(
                ColumnType::MYSQL_TYPE_LONG,
                ColumnFlags::empty(),
                11,
                BINARY_COLLATION
            ),
            CellForm::Text
        );
    }

    #[test]
    fn writes_bytes_in_hexadecimal_whatever_they_read_as() {
        for (bytes, expected) in [
            (&[0x00][..], "0x00"),
            (&[0x01], "0x01"),
            (&[0x07], "0x07"),
            (&[0xFF], "0xFF"),
            (b"abc", "0x616263"),
            (&[], "0x"),
        ] {
            assert_eq!(text(bytes, CellForm::Bytes).unwrap(), expected);
        }
    }

    #[test]
    fn writes_bits_at_the_width_of_the_field() {
        assert_eq!(text(&[0x00], CellForm::Bits(1)).unwrap(), "0");
        assert_eq!(text(&[0x01], CellForm::Bits(1)).unwrap(), "1");
        assert_eq!(text(&[0x07], CellForm::Bits(8)).unwrap(), "00000111");
        assert_eq!(
            text(&[0xFF; 8], CellForm::Bits(64)).unwrap(),
            "1".repeat(64)
        );
    }

    #[test]
    fn writes_a_vector_as_a_list() {
        let bytes = [
            0x00, 0x00, 0x80, 0x3F, 0x00, 0x00, 0x20, 0x40, 0x66, 0x66, 0x46, 0xC0, 0xEC, 0x78,
            0xAD, 0x60,
        ];
        assert_eq!(
            text(&bytes, CellForm::Vector).unwrap(),
            "[1, 2.5, -3.1, 100000000000000000000]"
        );
        assert_eq!(text(&[], CellForm::Vector).unwrap(), "[]");
        assert_eq!(text(&[0x01, 0x02], CellForm::Vector).unwrap(), "0x0102");
        assert_eq!(
            name(
                ColumnType::MYSQL_TYPE_VECTOR,
                ColumnFlags::empty(),
                12,
                0,
                63
            ),
            "VECTOR(3)"
        );
    }
}
