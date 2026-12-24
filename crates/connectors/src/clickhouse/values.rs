//! Values and types of ClickHouse, in the neutral forms of
//! `crate::columns`: the family of a type from its name, wrappers left aside
//! (`Nullable`, `LowCardinality`), and the text of a cell from its field of
//! `TabSeparated` (`docs/reference/SQL-COMPARISON.md`, section 9, "Text of the
//! values").
//!
//! The server writes the text of every type; Prisme only undoes the escapes
//! of the format, but for those of the strings of a nested value, which are
//! part of its text (`['it\'s']`), writes the floating-point numbers in plain decimal, and
//! the states of the aggregates, which are bytes, in hexadecimal. A `String`
//! holds any bytes: a text, in hexadecimal only when it is not UTF-8.

use super::server_text::split;
use crate::columns::{Cell, ColumnTypeInfo, TypeFamily, hex, text_or_hex};
use crate::number_text::plain_decimal;

/// Field of a NULL. The text `\N` is escaped (`\\N`).
const NULL: &[u8] = b"\\N";

/// Type of a column of name `name`, as the server writes it: its family and
/// its name whole, `Nullable` included.
pub(super) fn column_type(name: &str) -> ColumnTypeInfo {
    ColumnTypeInfo {
        family: family(name),
        name: name.to_string(),
        // The server does not tell the column a result reads.
        origin: None,
    }
}

/// Family of the type `name`; that of the type it wraps for `Nullable`,
/// `LowCardinality` and `SimpleAggregateFunction`, which holds a value.
pub(super) fn family(name: &str) -> TypeFamily {
    let (base, arguments) = parts(name);
    match base {
        "Nullable" | "LowCardinality" => family(arguments),
        "SimpleAggregateFunction" => {
            let value = split(arguments).get(1).copied();
            value.map_or(TypeFamily::Other, family)
        }
        // The bytes of a state, read by the functions `...Merge` alone.
        "AggregateFunction" => TypeFamily::Binary,
        "Bool" => TypeFamily::Boolean,
        "BFloat16" => TypeFamily::Float,
        "String" | "FixedString" => TypeFamily::Text,
        "Date" | "Date32" => TypeFamily::Date,
        "DateTime" | "DateTime32" | "DateTime64" => TypeFamily::Datetime,
        "Time" | "Time64" => TypeFamily::Time,
        "UUID" => TypeFamily::Uuid,
        "IPv4" | "IPv6" => TypeFamily::Network,
        "Array" | "QBit" => TypeFamily::List,
        "Tuple" | "Nested" => TypeFamily::Struct,
        "Map" => TypeFamily::Map,
        "Variant" | "Dynamic" => TypeFamily::Variant,
        "JSON" | "Object" => TypeFamily::Json,
        "Geometry" | "Point" | "Ring" | "LineString" | "MultiLineString" | "MultiPoint"
        | "Polygon" | "MultiPolygon" => TypeFamily::Geometry,
        _ => sized(base),
    }
}

/// Family of the types whose name ends with their size or their unit
/// (`UInt256`, `Decimal64`, `Enum8`, `IntervalDay`).
fn sized(base: &str) -> TypeFamily {
    let families = [
        ("UInt", TypeFamily::Integer),
        // Before `Int`, whose letters it starts with.
        ("Interval", TypeFamily::Interval),
        ("Int", TypeFamily::Integer),
        ("Float", TypeFamily::Float),
        ("Decimal", TypeFamily::Decimal),
        ("Enum", TypeFamily::Enum),
    ];
    families
        .into_iter()
        .find(|(prefix, _)| base.starts_with(prefix))
        .map_or(TypeFamily::Other, |(_, family)| family)
}

/// Does a column of type `name` accept NULL?
pub(super) fn nullable(name: &str) -> bool {
    match parts(name) {
        ("Nullable", _) => true,
        ("LowCardinality", inner) => nullable(inner),
        _ => false,
    }
}

/// Name of the type `name` and what its brackets hold: `("DateTime64", "3,
/// 'UTC'")`.
fn parts(name: &str) -> (&str, &str) {
    match name.split_once('(') {
        Some((base, arguments)) => (base, arguments.strip_suffix(')').unwrap_or(arguments)),
        None => (name, ""),
    }
}

/// How the values of a column are written.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum CellForm {
    /// The text of the server.
    Text,
    /// A list, a tuple or a map: its strings are escaped once, for its own
    /// text and not for the format, which stays as is.
    Nested,
    /// A value of one of several types: a text or a nested value.
    Variant,
    /// A floating-point number, in plain decimal.
    Float,
    /// Bytes, in hexadecimal.
    Bytes,
}

impl CellForm {
    /// Form of the values of a column of family `family`.
    pub(super) fn of(family: TypeFamily) -> Self {
        match family {
            TypeFamily::Float => Self::Float,
            TypeFamily::Binary => Self::Bytes,
            TypeFamily::List | TypeFamily::Struct | TypeFamily::Map | TypeFamily::Geometry => {
                Self::Nested
            }
            TypeFamily::Variant => Self::Variant,
            _ => Self::Text,
        }
    }
}

/// Cell of the field `field` of a line, written in the form `form`.
pub(super) fn cell(field: &[u8], form: CellForm) -> Cell {
    if field == NULL {
        return None;
    }
    let as_is = match form {
        CellForm::Nested => true,
        CellForm::Variant => has_bare_quote(field),
        CellForm::Text | CellForm::Float | CellForm::Bytes => false,
    };
    if as_is {
        return Some(text_or_hex(field.to_vec()));
    }
    let bytes = unescaped(field);
    Some(match form {
        CellForm::Text | CellForm::Nested | CellForm::Variant => text_or_hex(bytes),
        CellForm::Float => {
            let text = text_or_hex(bytes);
            plain_decimal(&text).into_owned()
        }
        CellForm::Bytes => hex(&bytes),
    })
}

/// Fields of the line `line`, without its line break.
pub(super) fn fields(line: &[u8]) -> impl Iterator<Item = &[u8]> {
    line.split(|byte| *byte == b'\t')
}

/// Texts of the line `line`, `None` for NULL.
pub(super) fn texts(line: &[u8]) -> Vec<Option<String>> {
    fields(line)
        .map(|field| cell(field, CellForm::Text))
        .collect()
}

/// Does the field `field` hold a quote without a backslash before it? The
/// format escapes every quote of a text: only a nested value holds one.
fn has_bare_quote(field: &[u8]) -> bool {
    let mut escaped = false;
    field.iter().any(|&byte| {
        let bare = byte == b'\'' && !escaped;
        escaped = byte == b'\\' && !escaped;
        bare
    })
}

/// Bytes of the field `field`, the escapes of `TabSeparated` undone.
fn unescaped(field: &[u8]) -> Vec<u8> {
    let mut bytes = Vec::with_capacity(field.len());
    let mut rest = field;
    while let Some(slash) = rest.iter().position(|byte| *byte == b'\\') {
        bytes.extend_from_slice(&rest[..slash]);
        let Some(&escaped) = rest.get(slash + 1) else {
            break;
        };
        bytes.push(match escaped {
            b'b' => 0x08,
            b'f' => 0x0C,
            b'n' => b'\n',
            b'r' => b'\r',
            b't' => b'\t',
            b'0' => 0,
            other => other,
        });
        rest = &rest[slash + 2..];
    }
    bytes.extend_from_slice(rest);
    bytes
}

/// `name` between backticks, as the statements of ClickHouse read it.
pub(super) fn quoted_name(name: &str) -> String {
    format!("`{}`", name.replace('\\', "\\\\").replace('`', "\\`"))
}

/// `text` as a string literal, whose backslashes escape.
pub(super) fn literal(text: &str) -> String {
    format!("'{}'", text.replace('\\', "\\\\").replace('\'', "\\'"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn gives_each_type_its_family() {
        for (name, expected) in [
            ("UInt256", TypeFamily::Integer),
            ("Int8", TypeFamily::Integer),
            ("Float32", TypeFamily::Float),
            ("Decimal(18, 4)", TypeFamily::Decimal),
            ("LowCardinality(Nullable(String))", TypeFamily::Text),
            ("FixedString(4)", TypeFamily::Text),
            ("Nullable(DateTime64(3, 'UTC'))", TypeFamily::Datetime),
            ("Enum8('a, (' = 1)", TypeFamily::Enum),
            ("IntervalDay", TypeFamily::Interval),
            ("Array(Nullable(Int32))", TypeFamily::List),
            ("Tuple(a UInt8, b String)", TypeFamily::Struct),
            ("Map(String, UInt8)", TypeFamily::Map),
            ("Variant(String, UInt64)", TypeFamily::Variant),
            ("IPv6", TypeFamily::Network),
            ("AggregateFunction(sum, UInt8)", TypeFamily::Binary),
            ("SimpleAggregateFunction(sum, UInt64)", TypeFamily::Integer),
            (
                "SimpleAggregateFunction(groupArrayArray(10), Array(String))",
                TypeFamily::List,
            ),
            ("Nullable(Nothing)", TypeFamily::Other),
        ] {
            assert_eq!(family(name), expected, "{name}");
        }
        assert!(nullable("Nullable(Int32)"));
        assert!(nullable("LowCardinality(Nullable(String))"));
        assert!(!nullable("Array(Nullable(Int32))"));
    }

    #[test]
    fn writes_each_value_in_the_form_of_its_column() {
        let text = |field: &[u8]| cell(field, CellForm::Text);
        assert_eq!(text(b"\\N"), None);
        assert_eq!(text(b"\\\\N").as_deref(), Some("\\N"));
        assert_eq!(text(b"").as_deref(), Some(""));
        assert_eq!(text(b"a\\tb\\n\\'c\\\\").as_deref(), Some("a\tb\n'c\\"));
        assert_eq!(text(b"ab\\0\\0").as_deref(), Some("ab\0\0"));
        assert_eq!(text(b"\\0\xff\x80").as_deref(), Some("0x00FF80"));
        assert_eq!(cell(b"1e-7", CellForm::Float).as_deref(), Some("0.0000001"));
        assert_eq!(cell(b"nan", CellForm::Float).as_deref(), Some("nan"));
        assert_eq!(cell(b"\\0a", CellForm::Bytes).as_deref(), Some("0x0061"));
    }

    #[test]
    fn keeps_the_escapes_of_the_strings_of_a_nested_value() {
        let read = |field: &[u8], family| cell(field, CellForm::of(family)).unwrap();
        let list = br"['it\'s','n\nl']";
        assert_eq!(read(list, TypeFamily::List), r"['it\'s','n\nl']");
        assert_eq!(read(br"(1,'a\\')", TypeFamily::Struct), r"(1,'a\\')");
        assert_eq!(read(br"{'k\'':1}", TypeFamily::Map), r"{'k\'':1}");
        // A variant holds a list, or a text that reads as one.
        assert_eq!(read(list, TypeFamily::Variant), r"['it\'s','n\nl']");
        assert_eq!(read(br"[\'it\\\'s\']", TypeFamily::Variant), r"['it\'s']");
        assert_eq!(read(br"q\'", TypeFamily::Variant), "q'");
    }

    #[test]
    fn quotes_the_names_and_the_texts() {
        assert_eq!(quoted_name("a`b\\"), "`a\\`b\\\\`");
        assert_eq!(literal("it's \\"), "'it\\'s \\\\'");
    }
}
