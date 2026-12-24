//! Columns and cells of a result, whatever the engine: the family and the
//! native name of a column's type, the column of a table it reads, and the
//! text of its cells. Each connector describes its columns in these terms
//! (`mysql::values` for MySQL and MariaDB), aligns them by their family
//! (`TypeFamily::is_right_aligned`), and writes binary data alike
//! (`hex`, `bits`, `text_or_hex`).
//!
//! The text of a cell follows the family of its column, never its value
//! alone, so that every engine writes the same value the same way, and a
//! column keeps one form from row to row (contract suite,
//! `writes_bytes_and_bits_alike`):
//!
//! - `Binary`: always in hexadecimal (`hex`, `0x616263`), even when the
//!   bytes read as UTF-8;
//! - `Bit`: binary digits, as many as the width of the type (`bits`,
//!   `00000111` for a `BIT(8)`), or the digits the engine writes itself
//!   (DuckDB);
//! - `Text`: the text as it is; only one that is not UTF-8 goes into
//!   hexadecimal (`text_or_hex`).

use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// Value of a result cell: `None` for NULL, otherwise text.
///
/// Everything is sent as text, numbers included: no loss of precision on a
/// `BIGINT UNSIGNED` or a `DECIMAL`; numbers are written in plain decimal
/// (`number_text`). Fine typing will come with the `types` crate.
pub type Cell = Option<String>;

/// Family of a column type, for the icon of the grid's header.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
#[serde(rename_all = "snake_case")]
pub enum TypeFamily {
    /// `BOOLEAN` (DuckDB).
    Boolean,
    /// `TINYINT` to `BIGINT`, `HUGEINT` and `BIGNUM` of DuckDB.
    Integer,
    /// `DECIMAL`.
    Decimal,
    /// `FLOAT`, `DOUBLE`.
    Float,
    /// `CHAR`, `VARCHAR`, `TEXT`.
    Text,
    /// `BINARY`, `VARBINARY`, `BLOB`.
    Binary,
    /// `DATE`.
    Date,
    /// `TIME`.
    Time,
    /// `DATETIME`, `TIMESTAMP`.
    Datetime,
    /// `YEAR`.
    Year,
    /// `JSON` (MySQL).
    Json,
    /// `BIT`.
    Bit,
    /// `ENUM`.
    Enum,
    /// `SET`.
    Set,
    /// `GEOMETRY` and its derivatives.
    Geometry,
    /// `UUID` (DuckDB).
    Uuid,
    /// `INTERVAL` (DuckDB).
    Interval,
    /// `LIST` and `ARRAY` (DuckDB): `[1, 2]`; `VECTOR` (MySQL): `[1, 2.5]`.
    List,
    /// `STRUCT` (DuckDB): `{'a': 1}`.
    Struct,
    /// `MAP` (DuckDB): `{k=1}`; `hstore` (PostgreSQL): `"k"=>"1"`.
    Map,
    /// `UNION` (DuckDB).
    Union,
    /// `VARIANT` (DuckDB 2.0): a value of any type.
    Variant,
    /// Range of values and set of ranges (PostgreSQL): `[1,10)`,
    /// `{[1,3),[5,8)}`.
    Range,
    /// Network address (PostgreSQL): `inet`, `cidr`, `macaddr`.
    Network,
    /// Other type, or `NULL` (column of a `NULL` expression).
    Other,
}

impl TypeFamily {
    /// Are the values of the family right-aligned in the grid: numbers,
    /// dates and times?
    pub fn is_right_aligned(self) -> bool {
        matches!(
            self,
            Self::Integer
                | Self::Decimal
                | Self::Float
                | Self::Date
                | Self::Time
                | Self::Datetime
                | Self::Year
                | Self::Interval
        )
    }
}

/// Bytes as Prisme shows binary data, in uppercase hexadecimal after `0x`,
/// as MySQL writes its binary literals.
pub fn hex(bytes: &[u8]) -> String {
    let mut text = String::with_capacity(2 + 2 * bytes.len());
    text.push_str("0x");
    for byte in bytes {
        text.push_str(&format!("{byte:02X}"));
    }
    text
}

/// Bits of a bit field as Prisme shows them: binary digits, `width` of them,
/// from the bytes of the value in big-endian order (`0x07` of a `BIT(8)` gives
/// `00000111`). Digits beyond the width are left out, missing ones are zeros.
pub fn bits(bytes: &[u8], width: usize) -> String {
    let digits: String = bytes.iter().map(|byte| format!("{byte:08b}")).collect();
    let start = digits.len().saturating_sub(width);
    format!("{:0>width$}", &digits[start..])
}

/// Text of bytes an engine gives as text: as it is when it is UTF-8, else
/// in hexadecimal (`hex`), as binary data.
pub fn text_or_hex(bytes: Vec<u8>) -> String {
    String::from_utf8(bytes).unwrap_or_else(|error| hex(error.as_bytes()))
}

/// Type of a result column: its family and its native name, and the column
/// of a table it reads.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct ColumnTypeInfo {
    /// Family of the type.
    pub family: TypeFamily,
    /// Name of the type in the server's dialect: `INT UNSIGNED`,
    /// `DECIMAL(10,2)`, `VARCHAR(20)`, `DATETIME(6)`...
    pub name: String,
    /// Column of a table the result column reads; absent for an expression, a
    /// `UNION`, and a result saved before the origin was recorded.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub origin: Option<ColumnOrigin>,
}

/// Column of a table a result column reads, as the metadata of the result
/// tell it (`docs/reference/SQL-COMPARISON.md`, section 3.15).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct ColumnOrigin {
    /// Database of the table.
    pub schema: String,
    /// Table. A view gives its own name, and MariaDB the alias of a derived
    /// table.
    pub table: String,
    /// Column of the table.
    pub column: String,
    /// Does the column belong to the primary key of its table? The values of
    /// the result can still repeat, through a join.
    pub primary_key: bool,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn aligns_numbers_dates_and_times_to_the_right() {
        for family in [
            TypeFamily::Integer,
            TypeFamily::Decimal,
            TypeFamily::Float,
            TypeFamily::Date,
            TypeFamily::Time,
            TypeFamily::Datetime,
            TypeFamily::Year,
        ] {
            assert!(family.is_right_aligned(), "{family:?}");
        }
        for family in [
            TypeFamily::Text,
            TypeFamily::Binary,
            TypeFamily::Bit,
            TypeFamily::Other,
        ] {
            assert!(!family.is_right_aligned(), "{family:?}");
        }
    }

    #[test]
    fn writes_binary_data_in_hexadecimal() {
        assert_eq!(hex(&[0x00, 0xFF, 0x1A]), "0x00FF1A");
        assert_eq!(hex(&[]), "0x");
        assert_eq!(text_or_hex("clé €".as_bytes().to_vec()), "clé €");
        assert_eq!(text_or_hex(vec![0xFF, 0x00]), "0xFF00");
    }

    #[test]
    fn writes_bits_at_the_width_of_their_type() {
        assert_eq!(bits(&[0x00], 1), "0");
        assert_eq!(bits(&[0x01], 1), "1");
        assert_eq!(bits(&[0x07], 8), "00000111");
        assert_eq!(bits(&[0x01, 0x00], 9), "100000000");
        assert_eq!(bits(&[0xFF; 8], 64), "1".repeat(64));
        // Fewer bytes than the width: zeros in front.
        assert_eq!(bits(&[0x05], 12), "000000000101");
        assert_eq!(bits(&[], 3), "000");
    }
}
