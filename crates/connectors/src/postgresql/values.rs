//! Values and types of the columns of PostgreSQL, in the neutral forms of
//! `crate::columns` (`docs/roadmaps/POSTGRESQL.md`, decisions 16, 17, 32,
//! 37 and 41).
//!
//! Every value comes as the text of the server (`Bind` asks every result as
//! text), written as PostgreSQL writes it (`docs/reference/SQL-COMPARISON.md`,
//! section 8, "Text of the values"), but for the families whose text
//! Prisme writes the same for every engine: `bytea` in hexadecimal (`0x…`,
//! `columns::hex`), a floating-point number in plain decimal
//! (`number_text`), `money` in plain decimal (`money_decimal`), and the
//! bytes that are not UTF-8 in hexadecimal (`columns::text_or_hex`). A
//! boolean stays `t` or `f`, the geometries of PostGIS their hexadecimal
//! EWKB.
//!
//! The type of a column is named by its OID: the types of the database,
//! read when the session opens (`TYPES_QUERY`), give its name and its
//! family; its modifier (`varchar(20)`, `numeric(10,2)`) is written by
//! Prisme, as `format_type` writes it. Its origin (`table_oid`,
//! `column_id` of `RowDescription`) is resolved into its schema, table and
//! column by the relations of the catalog (`RELATIONS_QUERY`).

use std::borrow::Cow;
use std::collections::HashMap;

use crate::columns::{Cell, ColumnOrigin, TypeFamily, text_or_hex};
use crate::number_text::plain_decimal;

/// Types of a database, with their name, their kind (`typtype`) and their
/// category (`typcategory`), cast to `text`: a `"char"` joins a text by
/// `||` no more from 15 (`docs/reference/SQL-COMPARISON.md`, section 8,
/// "Catalog").
pub(super) const TYPES_QUERY: &str =
    "SELECT oid, format_type(oid, NULL), typtype::text, typcategory::text FROM pg_type";

/// Types of `oids`, those `TYPES_QUERY` did not give (made since the
/// session opened), as it reads them.
pub(super) fn types_query(oids: &[u32]) -> String {
    format!("{TYPES_QUERY} WHERE oid IN ({})", list(oids))
}

/// Columns of the relations `oids`: their schema, their name, and each
/// column with its number, its name, and whether it is in the primary key.
pub(super) fn relations_query(oids: &[u32]) -> String {
    format!(
        "SELECT c.oid, n.nspname, c.relname, a.attnum, a.attname, \
         coalesce(a.attnum = ANY (i.indkey), false) \
         FROM pg_class c JOIN pg_namespace n ON n.oid = c.relnamespace \
         JOIN pg_attribute a ON a.attrelid = c.oid AND a.attnum > 0 AND NOT a.attisdropped \
         LEFT JOIN pg_index i ON i.indrelid = c.oid AND i.indisprimary \
         WHERE c.oid IN ({})",
        list(oids)
    )
}

/// OIDs as the list of an `IN`.
fn list(oids: &[u32]) -> String {
    oids.iter()
        .map(u32::to_string)
        .collect::<Vec<_>>()
        .join(", ")
}

/// OID of `bytea`.
const BYTEA: u32 = 17;
/// OID of `"char"`, a single byte.
const CHAR: u32 = 18;
/// OID of `macaddr8`.
const MACADDR8: u32 = 774;
/// OID of `macaddr`.
const MACADDR: u32 = 829;
/// OID of `float4`.
const FLOAT4: u32 = 700;
/// OID of `float8`.
const FLOAT8: u32 = 701;
/// OID of `money`.
const MONEY: u32 = 790;
/// OID of `bpchar` (`character`).
const BPCHAR: u32 = 1042;
/// OID of `varchar` (`character varying`).
const VARCHAR: u32 = 1043;
/// OID of `time`.
const TIME: u32 = 1083;
/// OID of `timestamp`.
const TIMESTAMP: u32 = 1114;
/// OID of `timestamptz`.
const TIMESTAMPTZ: u32 = 1184;
/// OID of `timetz`.
const TIMETZ: u32 = 1266;
/// OID of `bit`.
const BIT: u32 = 1560;
/// OID of `varbit` (`bit varying`).
const VARBIT: u32 = 1562;
/// OID of `numeric`.
const NUMERIC: u32 = 1700;

/// Size of the header of a modifier of a type of characters or of a
/// `numeric` (`VARHDRSZ`).
const VARHDRSZ: i32 = 4;

/// A type of the database.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct PgType {
    /// Its name, as `format_type` writes it (`integer`, `character
    /// varying`, `integer[]`, `demo.mood`).
    pub name: String,
    /// Its kind (`typtype`): `b` base, `c` composite, `d` domain, `e`
    /// enumeration, `m` multirange, `p` pseudo-type, `r` range.
    pub kind: char,
    /// Its category (`typcategory`): `A` array, `N` number, `S` string...
    pub category: char,
}

/// Types of a database, by OID.
#[derive(Debug, Default)]
pub(crate) struct Types {
    /// Each type known.
    types: HashMap<u32, PgType>,
}

impl Types {
    /// Adds the types of the rows of `TYPES_QUERY`.
    pub(super) fn add(&mut self, rows: Vec<Vec<Option<String>>>) {
        for row in rows {
            let mut cells = row.into_iter();
            let mut next = || cells.next().flatten().unwrap_or_default();
            let (oid, name, kind, category) = (next(), next(), next(), next());
            let Ok(oid) = oid.parse() else {
                continue;
            };
            let first = |text: &str| text.chars().next().unwrap_or(' ');
            self.types.insert(
                oid,
                PgType {
                    kind: first(&kind),
                    category: first(&category),
                    name,
                },
            );
        }
    }

    /// Is the type `oid` known?
    pub(super) fn knows(&self, oid: u32) -> bool {
        self.types.contains_key(&oid)
    }

    /// Family and name of the type `oid` with its modifier `modifier`
    /// (`-1`: none); a type unknown is named by its OID.
    pub(super) fn describe(&self, oid: u32, modifier: i32) -> (TypeFamily, String) {
        match self.types.get(&oid) {
            Some(known) => (
                family(oid, known),
                with_modifier(oid, &known.name, modifier),
            ),
            None => (TypeFamily::Other, format!("oid {oid}")),
        }
    }
}

/// Family of the type `oid`, by its kind, its category and, among the
/// numbers, the dates and the types of the user, its name.
fn family(oid: u32, known: &PgType) -> TypeFamily {
    match known.kind {
        'e' => return TypeFamily::Enum,
        'c' => return TypeFamily::Struct,
        'r' | 'm' => return TypeFamily::Range,
        _ => {}
    }
    let name = known.name.as_str();
    match known.category {
        'A' => TypeFamily::List,
        'B' => TypeFamily::Boolean,
        'D' if name == "date" => TypeFamily::Date,
        'D' if name.starts_with("time ") || name == "time" => TypeFamily::Time,
        'D' => TypeFamily::Datetime,
        'G' => TypeFamily::Geometry,
        'I' => TypeFamily::Network,
        'N' => match oid {
            20 | 21 | 23 | 26 => TypeFamily::Integer,
            FLOAT4 | FLOAT8 => TypeFamily::Float,
            NUMERIC | MONEY => TypeFamily::Decimal,
            // The types of the catalog (`regclass`, `regtype`...) write names.
            _ if name.starts_with("reg") => TypeFamily::Text,
            _ => TypeFamily::Other,
        },
        'R' => TypeFamily::Range,
        'S' => TypeFamily::Text,
        'T' => TypeFamily::Interval,
        'V' => TypeFamily::Bit,
        // `bytea` and the MAC addresses are of the category of the types of
        // the user (`docs/reference/TYPE-FAMILIES.md`).
        'U' if oid == BYTEA => TypeFamily::Binary,
        'U' if oid == MACADDR || oid == MACADDR8 => TypeFamily::Network,
        // `"char"`, of the category of strings until version 14, internal
        // from 15.
        'Z' if oid == CHAR => TypeFamily::Text,
        'U' => match name.rsplit('.').next().unwrap_or(name) {
            "json" | "jsonb" => TypeFamily::Json,
            "uuid" => TypeFamily::Uuid,
            // Types written as a text: XML, the full text search, JSON paths,
            // and the labels of `ltree` and the numbers of `isn`.
            "xml" | "tsvector" | "tsquery" | "jsonpath" | "ltree" | "lquery" | "ltxtquery"
            | "isbn" | "isbn13" | "ismn" | "ismn13" | "issn" | "issn13" | "ean13" | "upc" => {
                TypeFamily::Text
            }
            // Keys and their values (`"a"=>"1"`), as a map of DuckDB.
            "hstore" => TypeFamily::Map,
            "geometry" | "geography" | "box2d" | "box3d" => TypeFamily::Geometry,
            _ => TypeFamily::Other,
        },
        'P' if name == "record" => TypeFamily::Struct,
        _ => TypeFamily::Other,
    }
}

/// Name of a type with its modifier, as `format_type` writes it: the
/// length of the types of characters and of bits, the precision and scale
/// of `numeric`, the precision of the seconds of the times.
fn with_modifier(oid: u32, name: &str, modifier: i32) -> String {
    if modifier < 0 {
        return name.to_string();
    }
    match oid {
        BPCHAR | VARCHAR => format!("{name}({})", modifier - VARHDRSZ),
        BIT | VARBIT => format!("{name}({modifier})"),
        NUMERIC => {
            let packed = modifier - VARHDRSZ;
            // The scale is a signed 11 bits from 15, positive before.
            let scale = ((packed & 0x7FF) ^ 0x400) - 0x400;
            format!("{name}({},{scale})", (packed >> 16) & 0xFFFF)
        }
        TIME | TIMETZ | TIMESTAMP | TIMESTAMPTZ => match name.split_once(' ') {
            Some((base, zone)) => format!("{base}({modifier}) {zone}"),
            None => format!("{name}({modifier})"),
        },
        _ => name.to_string(),
    }
}

/// How the values of a column are written.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum CellForm {
    /// As the server writes them, in hexadecimal when they are not UTF-8.
    Text,
    /// `bytea`, from `\x…` to `0x…`.
    Bytes,
    /// A floating-point number, in plain decimal.
    Float,
    /// `money`, in plain decimal with the digits of its currency.
    Money,
}

impl CellForm {
    /// Form of the values of the type `oid`.
    pub(super) fn of(oid: u32) -> Self {
        match oid {
            BYTEA => Self::Bytes,
            FLOAT4 | FLOAT8 => Self::Float,
            MONEY => Self::Money,
            _ => Self::Text,
        }
    }
}

/// Text of a value received as `bytes`, of the form `form`, the currency of
/// the session having `money_scale` digits after its point.
pub(super) fn cell(bytes: &[u8], form: CellForm, money_scale: usize) -> Cell {
    let text = match std::str::from_utf8(bytes) {
        Ok(text) => text,
        Err(_) => return Some(text_or_hex(bytes.to_vec())),
    };
    Some(match form {
        CellForm::Text => text.to_string(),
        CellForm::Bytes => match text.strip_prefix("\\x") {
            Some(digits) => format!("0x{}", digits.to_ascii_uppercase()),
            // `bytea_output = 'escape'`, set by the user: as it is.
            None => text.to_string(),
        },
        CellForm::Float => match plain_decimal(text) {
            Cow::Borrowed(text) => text.to_string(),
            Cow::Owned(text) => text,
        },
        CellForm::Money => money_decimal(text, money_scale),
    })
}

/// Value of a `money` as PostgreSQL writes it in any locale, in plain
/// decimal (`docs/roadmaps/POSTGRESQL.md`, decision 32): its digits, read
/// whatever the symbol and the separators, the last `scale` of them after
/// the point, negative when the text has a `-` or parentheses.
pub(super) fn money_decimal(text: &str, scale: usize) -> String {
    let digits: String = text.chars().filter(char::is_ascii_digit).collect();
    let negative = text.contains('-') || text.contains('(');
    let digits = format!("{digits:0>width$}", width = scale + 1);
    let (whole, fraction) = digits.split_at(digits.len() - scale);
    let whole = whole.trim_start_matches('0');
    let whole = if whole.is_empty() { "0" } else { whole };
    let sign = if negative { "-" } else { "" };
    if scale == 0 {
        format!("{sign}{whole}")
    } else {
        format!("{sign}{whole}.{fraction}")
    }
}

/// A relation of the catalog, as the origin of the columns of a result
/// names it.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(super) struct Relation {
    /// Its schema.
    pub schema: String,
    /// Its name.
    pub name: String,
    /// Each column, by number: its name, and whether it is in the primary
    /// key.
    pub columns: HashMap<i16, (String, bool)>,
}

/// Relations of the catalog, by OID; `None` for an OID not found (a table
/// of a transaction not committed, out of reach of another connection).
#[derive(Debug, Default)]
pub(super) struct Relations {
    /// Each relation asked.
    relations: HashMap<u32, Option<Relation>>,
}

impl Relations {
    /// Has the relation `oid` been asked?
    pub(super) fn knows(&self, oid: u32) -> bool {
        self.relations.contains_key(&oid)
    }

    /// Adds the relations `asked`, from the rows of `relations_query`:
    /// those without a row are kept as not found.
    pub(super) fn add(&mut self, asked: &[u32], rows: Vec<Vec<Option<String>>>) {
        for oid in asked {
            self.relations.insert(*oid, None);
        }
        for row in rows {
            let mut cells = row.into_iter();
            let mut next = || cells.next().flatten().unwrap_or_default();
            let (oid, schema, name, number, column, primary) =
                (next(), next(), next(), next(), next(), next());
            let (Ok(oid), Ok(number)) = (oid.parse(), number.parse()) else {
                continue;
            };
            let relation = self
                .relations
                .entry(oid)
                .or_default()
                .get_or_insert_with(|| Relation {
                    schema,
                    name,
                    columns: HashMap::new(),
                });
            relation.columns.insert(number, (column, primary == "t"));
        }
    }

    /// Origin of the column `column` of the relation `oid`, when known.
    pub(super) fn origin(&self, oid: u32, column: i16) -> Option<ColumnOrigin> {
        let relation = self.relations.get(&oid)?.as_ref()?;
        let (name, primary_key) = relation.columns.get(&column)?;
        Some(ColumnOrigin {
            schema: relation.schema.clone(),
            table: relation.name.clone(),
            column: name.clone(),
            primary_key: *primary_key,
        })
    }

    /// Forgets every relation: their names or columns may have changed.
    pub(super) fn clear(&mut self) {
        self.relations.clear();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::columns::hex;

    fn types() -> Types {
        let row = |oid: &str, name: &str, kind: &str, category: &str| {
            [oid, name, kind, category]
                .map(|text| Some(text.to_string()))
                .to_vec()
        };
        let mut types = Types::default();
        types.add(vec![
            row("16", "boolean", "b", "B"),
            row("23", "integer", "b", "N"),
            row("1007", "integer[]", "b", "A"),
            row("701", "double precision", "b", "N"),
            row("1700", "numeric", "b", "N"),
            row("790", "money", "b", "N"),
            row("1043", "character varying", "b", "S"),
            row("1082", "date", "b", "D"),
            row("1083", "time without time zone", "b", "D"),
            row("1184", "timestamp with time zone", "b", "D"),
            row("1186", "interval", "b", "T"),
            row("3802", "jsonb", "b", "U"),
            row("2950", "uuid", "b", "U"),
            row("17", "bytea", "b", "U"),
            row("829", "macaddr", "b", "U"),
            row("774", "macaddr8", "b", "U"),
            row("18", "\"char\"", "b", "Z"),
            row("142", "xml", "b", "U"),
            row("3614", "tsvector", "b", "U"),
            row("16500", "public.hstore", "b", "U"),
            row("869", "inet", "b", "I"),
            row("3904", "int4range", "r", "R"),
            row("4451", "int4multirange", "m", "R"),
            row("2249", "record", "p", "P"),
            row("2205", "regclass", "b", "N"),
            row("16400", "demo.mood", "e", "E"),
            row("16410", "demo.pair", "c", "C"),
            row("17706", "geometry", "b", "U"),
        ]);
        types
    }

    #[test]
    fn gives_each_type_its_family() {
        let types = types();
        let family = |oid| types.describe(oid, -1).0;
        assert_eq!(family(16), TypeFamily::Boolean);
        assert_eq!(family(23), TypeFamily::Integer);
        assert_eq!(family(1007), TypeFamily::List);
        assert_eq!(family(701), TypeFamily::Float);
        assert_eq!(family(1700), TypeFamily::Decimal);
        assert_eq!(family(790), TypeFamily::Decimal);
        assert_eq!(family(1043), TypeFamily::Text);
        assert_eq!(family(1082), TypeFamily::Date);
        assert_eq!(family(1083), TypeFamily::Time);
        assert_eq!(family(1184), TypeFamily::Datetime);
        assert_eq!(family(1186), TypeFamily::Interval);
        assert_eq!(family(3802), TypeFamily::Json);
        assert_eq!(family(2950), TypeFamily::Uuid);
        assert_eq!(family(17), TypeFamily::Binary);
        assert_eq!(family(829), TypeFamily::Network);
        assert_eq!(family(774), TypeFamily::Network);
        assert_eq!(family(18), TypeFamily::Text);
        assert_eq!(family(142), TypeFamily::Text);
        assert_eq!(family(3614), TypeFamily::Text);
        assert_eq!(family(16500), TypeFamily::Map);
        assert_eq!(family(2205), TypeFamily::Text);
        assert_eq!(family(869), TypeFamily::Network);
        assert_eq!(family(3904), TypeFamily::Range);
        assert_eq!(family(4451), TypeFamily::Range);
        assert_eq!(family(2249), TypeFamily::Struct);
        assert_eq!(family(16400), TypeFamily::Enum);
        assert_eq!(family(16410), TypeFamily::Struct);
        assert_eq!(family(17706), TypeFamily::Geometry);
        assert_eq!(
            types.describe(99999, -1),
            (TypeFamily::Other, "oid 99999".to_string())
        );
    }

    #[test]
    fn names_a_type_with_its_modifier_as_postgresql() {
        let types = types();
        let name = |oid, modifier| types.describe(oid, modifier).1;
        assert_eq!(name(1043, 24), "character varying(20)");
        assert_eq!(name(1043, -1), "character varying");
        // numeric(10,2): ((10 << 16) | 2) + 4.
        assert_eq!(name(1700, (10 << 16 | 2) + 4), "numeric(10,2)");
        assert_eq!(name(1083, 3), "time(3) without time zone");
        assert_eq!(name(1184, 0), "timestamp(0) with time zone");
        assert_eq!(name(23, -1), "integer");
    }

    #[test]
    fn writes_the_values_of_each_form() {
        let cell = |text: &[u8], form| cell(text, form, 2).unwrap();
        assert_eq!(cell(b"\\xdeadbeef", CellForm::Bytes), "0xDEADBEEF");
        assert_eq!(cell(b"\\x", CellForm::Bytes), "0x");
        assert_eq!(cell(b"1e+20", CellForm::Float), "100000000000000000000");
        assert_eq!(cell(b"1e-07", CellForm::Float), "0.0000001");
        assert_eq!(cell(b"-Infinity", CellForm::Float), "-Infinity");
        assert_eq!(cell(b"$1,234.50", CellForm::Money), "1234.50");
        assert_eq!(cell(b"t", CellForm::Text), "t");
        assert_eq!(cell(&[0xE9], CellForm::Text), hex(&[0xE9]));
    }

    #[test]
    fn writes_money_in_plain_decimal_whatever_its_locale() {
        assert_eq!(money_decimal("$1,234.50", 2), "1234.50");
        assert_eq!(money_decimal("-$5.00", 2), "-5.00");
        assert_eq!(money_decimal("($5.00)", 2), "-5.00");
        assert_eq!(money_decimal("1 234,50 €", 2), "1234.50");
        assert_eq!(money_decimal("$0.07", 2), "0.07");
        assert_eq!(money_decimal("¥1,235", 0), "1235");
    }

    #[test]
    fn resolves_the_origin_of_a_column() {
        let mut relations = Relations::default();
        let row = |cells: [&str; 6]| cells.map(|text| Some(text.to_string())).to_vec();
        relations.add(
            &[16500, 16600],
            vec![
                row(["16500", "demo", "t", "1", "id", "t"]),
                row(["16500", "demo", "t", "2", "label", "f"]),
            ],
        );
        assert!(relations.knows(16600));
        assert_eq!(
            relations.origin(16500, 1),
            Some(ColumnOrigin {
                schema: "demo".to_string(),
                table: "t".to_string(),
                column: "id".to_string(),
                primary_key: true,
            })
        );
        assert_eq!(relations.origin(16500, 3), None);
        assert_eq!(relations.origin(16600, 1), None);
        relations.clear();
        assert!(!relations.knows(16500));
    }
}
