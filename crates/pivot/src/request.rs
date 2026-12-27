//! What a table of the Pivoteur asks (`Request`): its levels, its measures,
//! how its values show, its order and its layout, and the errors that
//! refuse it.

use std::fmt;

use prisme_store::NumberError;

use crate::absent::Filling;
use crate::dates::Precision;
use crate::filters::Filter;

/// Family of the type of a column, as far as the measures and the filters need
/// it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Family {
    /// Exact numbers: the `integer` and `decimal` families.
    Exact,
    /// Floats: the `float` family (`DOUBLE`).
    Float,
    /// Dates: the `date` family, which a filter compares in the order of time.
    Date,
    /// Instants: the `datetime` family, which a filter compares in the order of
    /// time.
    Datetime,
    /// Hours: the `time` family, which a filter compares in the order of time.
    Time,
    /// Any other family, which a filter compares by code points.
    Other,
}

impl Family {
    /// Does the column hold numbers, which `SUM` and `AVG` add up?
    pub(crate) fn is_number(self) -> bool {
        matches!(self, Family::Exact | Family::Float)
    }
}

/// Measure of a table.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Measure {
    /// `COUNT(*)`: number of rows.
    CountStar,
    /// `COUNT(col)`: number of rows where the column is not NULL.
    Count(usize),
    /// `COUNT(DISTINCT col)`: number of distinct values of a level whose cells
    /// are not NULL, told apart as the levels group them: those of its column,
    /// or its periods.
    CountDistinct(Level),
    /// `SUM(col)`: sum of the values of a column of numbers that are not
    /// NULL; NULL without any.
    Sum(usize),
    /// `SUM(DISTINCT col)`: sum of the distinct numbers of a column, told
    /// apart by value; NULL without any.
    SumDistinct(usize),
    /// `AVG(col)`: average of the values of a column of numbers that are not
    /// NULL; NULL without any.
    Avg(usize),
    /// `AVG(DISTINCT col)`: average of the distinct numbers of a column, told
    /// apart by value; NULL without any.
    AvgDistinct(usize),
    /// `MIN(col)`: first value of a level whose cell is not NULL: numbers by
    /// value, periods in the order of time, the rest by code points; NULL
    /// without any.
    Min(Level),
    /// `MAX(col)`: last value of a level whose cell is not NULL, in the order
    /// of `MIN`; NULL without any.
    Max(Level),
    /// `GROUP_CONCAT(col)`: values of a level whose cells are not NULL,
    /// joined into one text (`Concat`); NULL without any.
    GroupConcat(Box<Concat>),
}

impl Measure {
    /// Level whose values the measure reads, for `COUNT(DISTINCT col)`,
    /// `MIN(col)`, `MAX(col)` and `GROUP_CONCAT(col)`; the others read the cells
    /// of their column.
    pub(crate) fn level(&self) -> Option<Level> {
        match self {
            Measure::CountDistinct(level) | Measure::Min(level) | Measure::Max(level) => {
                Some(*level)
            }
            Measure::GroupConcat(concat) => Some(concat.level),
            _ => None,
        }
    }

    /// The same level, to change it.
    pub(crate) fn level_mut(&mut self) -> Option<&mut Level> {
        match self {
            Measure::CountDistinct(level) | Measure::Min(level) | Measure::Max(level) => {
                Some(level)
            }
            Measure::GroupConcat(concat) => Some(&mut concat.level),
            _ => None,
        }
    }
}

/// `GROUP_CONCAT` of a level, as MariaDB writes it: its values, joined into
/// one text.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Concat {
    /// Level of the values: its column, at a precision of its dates or not.
    pub level: Level,
    /// Is each value taken once (`DISTINCT`), the first in the order of the
    /// values? The values are told apart as the levels group them: by their
    /// text, or by their period.
    pub distinct: bool,
    /// Keys of the order of the values (`ORDER BY`), the first one first. The
    /// values they tie, and all of them without a key, follow the order of the
    /// rows.
    pub order: Vec<ConcatKey>,
    /// Text between two values (`SEPARATOR`).
    pub separator: String,
    /// Values skipped first (`OFFSET`).
    pub offset: u64,
    /// Values kept at most after them (`LIMIT`), `None` for all of them.
    pub limit: Option<u64>,
    /// Longest text, in bytes of UTF-8. Beyond, the text keeps the whole
    /// values that hold in it, followed by the separator, `…` and the number
    /// of values left out in parentheses (`a, b, …(3)`), as
    /// `LISTAGG … ON OVERFLOW TRUNCATE '…' WITH COUNT` of the standard.
    pub max_bytes: usize,
}

/// Key of the order of the values of a `GROUP_CONCAT`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ConcatKey {
    /// Column of the result, whose values compare as `MIN` and `MAX` compare
    /// them: numbers by value, any other value by code points.
    pub column: usize,
    /// Is the order descending? NULL comes first in ascending order, as in
    /// MariaDB, and last in descending order.
    pub descending: bool,
}

/// Level of a table: the values of a column, or what a precision keeps of
/// its dates or of its numbers.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Level {
    /// Column of the result.
    pub column: usize,
    /// Precision of its dates, or classes of its numbers; `None` for its values
    /// as they are.
    pub precision: Option<Precision>,
}

impl From<usize> for Level {
    /// Level of the values of a column, as they are.
    fn from(column: usize) -> Self {
        Level {
            column,
            precision: None,
        }
    }
}

/// Table asked of the engine.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Request {
    /// Levels of the rows, the outermost first.
    pub rows: Vec<Level>,
    /// Levels of the columns, the outermost first.
    pub columns: Vec<Level>,
    /// Measures, in the order of their zone.
    pub measures: Vec<Measure>,
    /// How each measure shows its values, by index; a measure left out shows
    /// them as they are. A filter on a measure always reads its values.
    pub show_as: Vec<ShowAs>,
    /// Filters, which combine by `AND`.
    pub filters: Vec<Filter>,
    /// Periods without a row each level of the rows shows, by index; a level left
    /// out, or without a precision, shows those of its rows alone.
    pub fill_rows: Vec<Option<Filling>>,
    /// Periods without a row each level of the columns shows, as `fill_rows`.
    pub fill_columns: Vec<Option<Filling>>,
}

impl Request {
    /// Every level of the request: those of its axes, of its measures and of its
    /// filters.
    pub(crate) fn levels_mut(&mut self) -> impl Iterator<Item = &mut Level> {
        let measured = self.measures.iter_mut().filter_map(Measure::level_mut);
        let filtered = self.filters.iter_mut().flat_map(Filter::levels_mut);
        let axes = self.rows.iter_mut().chain(&mut self.columns);
        axes.chain(measured).chain(filtered)
    }
}

/// How a measure shows its values (F-48): as they are, or as the percentage
/// each one makes of a total. A share needs numbers that add up: it suits
/// counts, sums and averages, and divides the value of a cell by that of its
/// total, rounded away from zero, as `100.0 * value / total` would be. A total
/// of 0 or NULL gives NULL, as MySQL, MariaDB and SQLite divide by zero
/// (`div.by_zero`, `docs/reference/SQL-COMPARISON.md`, section 3.4). The text of a share
/// ends with a narrow no-break space and `%` (`12.5 %`), and a sort compares
/// the shares as they are written.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum ShowAs {
    /// The values as they are.
    #[default]
    Value,
    /// Share of the total of its line, the row total: the values of the
    /// columns of a line, the totals of the columns apart, add up to 100 %.
    RowShare {
        /// Digits after the point, at most `MAX_SHARE_DECIMALS`.
        decimals: u8,
    },
    /// Share of the total of its column, the column total: the values of the
    /// lines of a column, the totals of the rows apart, add up to 100 %.
    ColumnShare {
        /// Digits after the point, at most `MAX_SHARE_DECIMALS`.
        decimals: u8,
    },
}

/// Most digits after the point of a share.
pub const MAX_SHARE_DECIMALS: u8 = 6;

/// Order of the lines and of the columns of a table (C-11, C-13). A sort
/// changes its layout alone, its values staying as they are.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Order {
    /// Order of the nodes of the rows, hence of the lines.
    pub rows: AxisOrder,
    /// Order of the nodes of the columns.
    pub columns: AxisOrder,
}

/// Order of the nodes of an axis, among those of one parent: a sort keeps the
/// hierarchy, and a total stays in its place.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct AxisOrder {
    /// Is each level in descending order, the outermost first? A level left
    /// out is ascending. The labels order the nodes, or those a value ties.
    pub descending: Vec<bool>,
    /// Values that rank the nodes before their labels.
    pub values: Option<ValueOrder>,
}

/// Layout of a table: the form of its lines and the totals shown on each axis.
/// A change lays the same nodes out again, without computing anything: each
/// total stays computed, and can still rank the nodes (`Order`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Layout {
    /// Form of the lines.
    pub form: Form,
    /// Totals of the rows.
    pub rows: Totals,
    /// Totals of the columns.
    pub columns: Totals,
}

/// Form of the lines of a table. The columns have none: their headers stack up.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Form {
    /// One column of labels, indented (C-07): a group has a line of its own,
    /// above its members, with its subtotal.
    #[default]
    Compact,
    /// One column of labels per level: a group has a line of its own, above its
    /// members, with its subtotal.
    Outline,
    /// One column of labels per level: a group starts on the line of its first
    /// member, and its subtotal has a line of its own, below its members.
    Tabular,
}

/// Totals shown on an axis.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Totals {
    /// Is the grand total shown?
    pub grand_total: bool,
    /// Is the subtotal of each level shown, the outermost first? A level left
    /// out shows it, and the last level has none.
    pub subtotals: Vec<bool>,
}

impl Default for Totals {
    /// Every total, as `GROUP BY ROLLUP`.
    fn default() -> Self {
        Totals {
            grand_total: true,
            subtotals: Vec::new(),
        }
    }
}

impl Totals {
    /// Are the values of a node of depth `depth` shown, on an axis of `levels`
    /// levels? The only node of an axis without levels holds all its values: it
    /// stays whatever the setting.
    pub(crate) fn show(&self, depth: usize, levels: usize) -> bool {
        match depth {
            0 => self.grand_total || levels == 0,
            depth if depth < levels => self.subtotals.get(depth - 1) != Some(&false),
            _ => true,
        }
    }
}

/// Values of a node of the other axis, which rank the nodes of an axis: its
/// column of values for the lines, its line for the columns. An empty cell
/// comes with NULL, first in ascending order (D22). A node that the table no
/// longer holds, the filter having left it out, ranks nothing.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ValueOrder {
    /// Values of the levels of the node, the outermost first, `None` for NULL.
    /// A shorter path reads a subtotal, an empty one the grand total.
    pub path: Vec<Option<String>>,
    /// Measure, by its index.
    pub measure: usize,
    /// Is the order descending?
    pub descending: bool,
}

/// Error of the engine. A computation that fails gives no table: its values
/// would be wrong.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Error {
    /// The result has no such column.
    UnknownColumn(usize),
    /// The result has no such row.
    UnknownRow(u32),
    /// The ranks of the values of a column do not match its dictionary.
    Ranks(usize),
    /// Measure `measure` adds up a column that does not hold numbers.
    NotNumeric {
        /// Measure, by its index.
        measure: usize,
    },
    /// A cell of a column of numbers is not a number, or is too large.
    Number {
        /// Column of the cell.
        column: usize,
        /// The problem of the cell.
        error: NumberError,
    },
    /// A value of measure `measure` goes beyond 128 bits.
    Overflow {
        /// Measure, by its index.
        measure: usize,
    },
    /// Measure `measure` is shown as a share, which its values cannot be:
    /// they do not add up (`MIN`, `MAX`, `GROUP_CONCAT`), or have more digits
    /// after the point than `MAX_SHARE_DECIMALS`.
    Share {
        /// Measure, by its index.
        measure: usize,
    },
    /// Filter `filter` adds up a column that does not hold numbers.
    FilterNotNumeric {
        /// Filter, by its index.
        filter: usize,
    },
    /// A value of the measure of filter `filter` goes beyond 128 bits.
    FilterOverflow {
        /// Filter, by its index.
        filter: usize,
    },
    /// An operand of filter `filter` cannot compare with its values.
    FilterOperand {
        /// Filter, by its index.
        filter: usize,
    },
    /// Classes are asked of column `column`, which does not hold numbers.
    ClassesNotNumeric {
        /// Column of the level.
        column: usize,
    },
    /// The numbers of column `column` are too far apart for their classes, or for
    /// their bounds, to hold in 128 bits.
    Classes {
        /// Column of the level.
        column: usize,
    },
    /// A cell that a precision or a comparison reads, in a row taken into
    /// account, is outside of the calendar, or of the day for an hour.
    InvalidDate {
        /// Column of the cell.
        column: usize,
        /// Row of the cell.
        row: u32,
    },
}

impl fmt::Display for Error {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Error::UnknownColumn(column) => write!(formatter, "no column {column}"),
            Error::UnknownRow(row) => write!(formatter, "no row {row}"),
            Error::Ranks(column) => write!(formatter, "ranks of column {column} inconsistent"),
            Error::NotNumeric { measure } => {
                write!(formatter, "measure {measure}: column without numbers")
            }
            Error::Number { column, error } => write!(formatter, "column {column}, {error}"),
            Error::Overflow { measure } => {
                write!(formatter, "measure {measure}: value beyond 128 bits")
            }
            Error::Share { measure } => {
                write!(formatter, "measure {measure}: no share of its values")
            }
            Error::FilterNotNumeric { filter } => {
                write!(formatter, "filter {filter}: column without numbers")
            }
            Error::FilterOverflow { filter } => {
                write!(formatter, "filter {filter}: value beyond 128 bits")
            }
            Error::FilterOperand { filter } => {
                write!(formatter, "filter {filter}: operand not comparable")
            }
            Error::ClassesNotNumeric { column } => {
                write!(formatter, "column {column}: classes of no numbers")
            }
            Error::Classes { column } => {
                write!(formatter, "column {column}: classes beyond 128 bits")
            }
            Error::InvalidDate { column, row } => {
                write!(
                    formatter,
                    "column {column}, row {row}: outside of the calendar"
                )
            }
        }
    }
}

impl std::error::Error for Error {}
