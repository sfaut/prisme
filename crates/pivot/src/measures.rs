//! Measures of a table: each row feeds the state of its finest group, then
//! the states of each set of groups merge into those of the coarser set.
//! Subtotals and totals are therefore computed from the rows, never from the
//! cells of the table.
//!
//! The states of the finest groups of a measure that adds up (`COUNT`, `SUM`,
//! `AVG`, `MIN`, `MAX`) are kept apart (`Partial`): the rows that arrive add
//! to them, and the coarser sets merge from them again for each table. The
//! measures of distinct values and `GROUP_CONCAT` read all their rows each
//! time.
//!
//! - `COUNT(*)` counts the rows, `COUNT(col)` the rows where the column is
//!   not NULL.
//! - `COUNT(DISTINCT col)` counts the distinct values of the column that are
//!   not NULL, told apart as the levels group them (`Dictionary`). A count
//!   of distinct values does not add up: each set of groups counts the
//!   pairs of a group and a value, without duplicates, that it takes from
//!   the finer set it merges.
//! - `SUM(col)` adds the values that are not NULL; without any, it is NULL.
//!   Exact numbers add up on 128 bits, and going beyond is an error; floats
//!   add up as `DOUBLE`.
//! - `SUM(DISTINCT col)` adds each number once per group, from the same
//!   pairs. Numbers are told apart by value: `1.0` and `1.00` are one number.
//! - `AVG(col)` and `AVG(DISTINCT col)` divide these sums by their number of
//!   values, once merged. An average of exact numbers is exact, with four
//!   more digits after the point than its column, rounded away from zero; an
//!   average of floats is a `DOUBLE`.
//! - `MIN(col)` and `MAX(col)` keep the first or the last value of each
//!   group, in the order of the column, and give its cell as it is; at a
//!   precision, the first or the last period, in the order of time, and give
//!   its label.
//!
//! - `GROUP_CONCAT(col)` joins the values of a level that are not NULL, as
//!   MariaDB does (`Concat`): in the order of its keys, NULL first in
//!   ascending order, then of the rows; each value once with `DISTINCT`, told
//!   apart as the levels group them; `OFFSET` and `LIMIT` after the order.
//!   A group whose values the window leaves out gives an empty text, a group
//!   without any value NULL. A total joins the values of its whole group.
//!   Beyond its longest text, in bytes, the text keeps the whole values that
//!   hold, then `…` and the number of values left out.
//!
//! The behaviours of the engines these rules follow are measured in
//! `docs/reference/SQL-COMPARISON.md`, section 3.6 (cases `agg.*`).

use std::cmp::Ordering;
use std::hash::Hash;
use std::iter;

use prisme_store::{Approx, Codes, Dictionary, Exact, ExactValues, FxMap, FxSet, growth};

use crate::groups::Merge;
use crate::{Concat, Engine, Level};

/// Digits an average of exact numbers adds after the point, as MySQL and
/// MariaDB do.
const AVERAGE_DIGITS: u32 = 4;

/// Code or row of a group without a value (`MIN`, `MAX`). The rows of a
/// result stay below it.
const NO_VALUE: u32 = u32::MAX;

/// Mark of a `GROUP_CONCAT` cut at its longest text, followed by the number
/// of values left out, in parentheses.
const CUT_MARK: &str = "…";

/// Values a measure reads.
pub(crate) enum Input<'a> {
    /// The rows themselves (`COUNT(*)`).
    Rows,
    /// Validity of the cells of a column (`COUNT(col)`).
    Cells(&'a [bool]),
    /// Codes of the values of a level, by row, and the validity of the cells
    /// of its column (`COUNT(DISTINCT col)`).
    Distinct(&'a Codes, &'a [bool]),
    /// Exact numbers of a column and their validity.
    Exact(&'a Exact, &'a [bool]),
    /// Floats of a column and their validity.
    Float(&'a Approx, &'a [bool]),
    /// Exact numbers of a column, their validity and the dictionary of the
    /// column, each number being added once per group.
    DistinctExact(&'a Exact, &'a [bool], &'a Dictionary),
    /// Floats of a column, their validity and the dictionary of the column,
    /// each number being added once per group.
    DistinctFloat(&'a Approx, &'a [bool], &'a Dictionary),
    /// Average of the numbers an input adds up.
    Average(Box<Input<'a>>),
    /// Values `MIN` or `MAX` compares.
    Extreme(Extreme<'a>),
    /// Values `GROUP_CONCAT` joins.
    Joined(Joined<'a>),
}

/// Values `MIN` or `MAX` compares.
#[derive(Clone, Copy)]
pub(crate) struct Extreme<'a> {
    /// Level of the values: its column, at a precision of its dates or not.
    pub level: Level,
    /// Codes of the values of the level.
    pub dictionary: &'a Dictionary,
    /// Rank of each code, in the order of the comparison.
    pub ranks: &'a [u32],
    /// Validity of the cells of the column.
    pub valid: &'a [bool],
    /// Keeps the last value (`MAX`), or the first one (`MIN`)?
    pub largest: bool,
}

/// Exact number beyond 128 bits.
#[derive(Debug, PartialEq, Eq)]
pub struct Overflow;

/// States of a measure, one per group.
#[derive(Debug)]
pub enum State {
    /// Counts.
    Count(Vec<u64>),
    /// Sums or averages of exact numbers, scaled to `scale`, and number of
    /// values added.
    Exact {
        /// Sum or average of each group.
        sums: Vec<i128>,
        /// Number of values added in each group.
        counts: Vec<u64>,
        /// Number of digits after the point.
        scale: u32,
    },
    /// Sums or averages of floats, and number of values added.
    Float {
        /// Sum or average of each group.
        sums: Vec<f64>,
        /// Number of values added in each group.
        counts: Vec<u64>,
    },
    /// Values of a level (`MIN`, `MAX`).
    Cells {
        /// Level of the values.
        level: Level,
        /// Row of the cell of each group, `NO_VALUE` without one.
        rows: Vec<u32>,
    },
    /// Text of each group (`GROUP_CONCAT`), `None` for NULL.
    Texts(Vec<Option<Box<str>>>),
    /// Percentage each group makes of its total (`ShowAs`), scaled to
    /// `decimals`, `None` for NULL.
    Shares {
        /// Share of each group.
        shares: Vec<Option<i128>>,
        /// Number of digits after the point.
        decimals: u32,
    },
}

/// Value of a measure for a cell of the table.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Value<'a> {
    /// No row falls into the cell: it stays empty.
    Empty,
    /// The measure is NULL.
    Null,
    /// Count.
    Count(u64),
    /// Exact number, scaled to the scale given with it.
    Exact(i128, u32),
    /// Float.
    Float(f64),
    /// Value of a level at a row of the result: its cell, or the label of its
    /// period.
    Cell(Level, u32),
    /// Text (`GROUP_CONCAT`).
    Text(&'a str),
    /// Share of a total, in percent, scaled to the number of digits after the
    /// point given with it.
    Share(i128, u32),
}

/// What follows the number of a share: a narrow no-break space, then `%`, as
/// French typography writes a percentage.
const SHARE_SUFFIX: &str = "\u{202F}%";

impl Value<'_> {
    /// Text of the value: `None` for an empty cell or NULL.
    pub fn text(self, engine: &Engine) -> Option<String> {
        match self {
            Value::Empty | Value::Null => None,
            Value::Count(count) => Some(count.to_string()),
            Value::Exact(value, scale) => Some(prisme_store::format_exact(value, scale)),
            Value::Float(value) => Some(prisme_store::format_float(value)),
            Value::Cell(level, row) => engine.level_value(level, row).map(str::to_owned),
            Value::Text(text) => Some(text.to_owned()),
            Value::Share(value, decimals) => Some(format!(
                "{}{SHARE_SUFFIX}",
                prisme_store::format_exact(value, decimals)
            )),
        }
    }

    /// Number of characters of the text of the value (`text`), without
    /// writing it: `None` for an empty cell or NULL.
    pub fn length(self, engine: &Engine) -> Option<usize> {
        let digits = |number: u128| {
            number
                .checked_ilog10()
                .map_or(1, |power| power as usize + 1)
        };
        let exact = |value: i128, scale: u32| {
            let whole = value.unsigned_abs() / 10u128.pow(scale);
            let fraction = if scale == 0 { 0 } else { 1 + scale as usize };
            usize::from(value < 0) + digits(whole) + fraction
        };
        match self {
            Value::Count(count) => Some(digits(u128::from(count))),
            Value::Exact(value, scale) => Some(exact(value, scale)),
            Value::Share(value, decimals) => {
                Some(exact(value, decimals) + SHARE_SUFFIX.chars().count())
            }
            Value::Float(value) => Some(prisme_store::float_length(value)),
            Value::Cell(level, row) => engine
                .level_value(level, row)
                .map(|text| text.chars().count()),
            Value::Text(text) => Some(text.chars().count()),
            Value::Empty | Value::Null => None,
        }
    }
}

/// Longest text of the values of a measure in a set of cells, in characters,
/// a NULL apart: the page gives it its own text.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Longest {
    /// Longest text of a value that is not NULL, 0 without any.
    pub text: usize,
    /// Is one of the values NULL?
    pub null: bool,
}

impl Longest {
    /// Longest text of two sets of cells together.
    pub fn max(self, other: Longest) -> Longest {
        Longest {
            text: self.text.max(other.text),
            null: self.null || other.null,
        }
    }

    /// Length of the longest text, a NULL counting `null_length` characters.
    pub fn length(self, null_length: usize) -> usize {
        if self.null {
            self.text.max(null_length)
        } else {
            self.text
        }
    }
}

/// What a sort compares of a value of a measure.
#[derive(Debug, Clone, Copy)]
pub(crate) enum SortKey<'a> {
    /// Empty cell or NULL, smaller than any value (D22).
    Missing,
    /// Count, exact number, or rank of a cell: the values of a measure share
    /// their scale.
    Exact(i128),
    /// Float, a `NaN` after the others.
    Float(f64),
    /// Text, compared by code points: the order of the bytes of UTF-8.
    Text(&'a str),
}

impl SortKey<'_> {
    /// Compares two keys of a measure.
    pub(crate) fn compare(self, other: Self) -> Ordering {
        match (self, other) {
            (SortKey::Missing, SortKey::Missing) => Ordering::Equal,
            (SortKey::Missing, _) => Ordering::Less,
            (_, SortKey::Missing) => Ordering::Greater,
            (SortKey::Exact(a), SortKey::Exact(b)) => a.cmp(&b),
            (SortKey::Float(a), SortKey::Float(b)) => a.total_cmp(&b),
            (SortKey::Text(a), SortKey::Text(b)) => a.cmp(b),
            // A measure gives a single kind of value: any order is total.
            (SortKey::Exact(_), _) => Ordering::Less,
            (_, SortKey::Exact(_)) => Ordering::Greater,
            (SortKey::Float(_), _) => Ordering::Less,
            (_, SortKey::Float(_)) => Ordering::Greater,
        }
    }
}

/// Rows a measure reads, with the groups they feed.
#[derive(Clone, Copy)]
struct Feed<'a> {
    /// Rows taken into account.
    selection: &'a [u32],
    /// Finest group of each selected row.
    finest: &'a [u32],
    /// Number of groups, all sets included.
    groups: usize,
    /// Merges of the sets of groups, in their order.
    merges: &'a [Merge],
}

/// Adds the states of each set of groups into those of the coarser set.
fn merge_counts(counts: &mut [u64], merges: &[Merge]) {
    for merge in merges {
        for (offset, &parent) in merge.parent_of.iter().enumerate() {
            counts[parent as usize] += counts[merge.source as usize + offset];
        }
    }
}

/// Pair of a group and of the code of a value, in one word, the group in the
/// high half: sorting the pairs gathers those of each group.
fn pair(group: u32, code: u32) -> u64 {
    (u64::from(group) << 32) | u64::from(code)
}

/// Removes the duplicate pairs, then visits the remaining ones: the group
/// and the code of each distinct value of each group.
fn visit_pairs(
    pairs: &mut Vec<u64>,
    visit: &mut impl FnMut(usize, usize) -> Result<(), Overflow>,
) -> Result<(), Overflow> {
    pairs.sort_unstable();
    pairs.dedup();
    for &pair in pairs.iter() {
        visit((pair >> 32) as usize, (pair as u32) as usize)?;
    }
    Ok(())
}

/// Visits the distinct valid codes of each group: the pairs of the finest
/// groups and of the codes of their rows, then, merge after merge, those
/// of each coarser set, taken from the pairs of the set it merges.
///
/// A set is known by its first group: the finest set starts at 0, and a
/// coarser set at the parent of the first group it merges, its groups
/// being numbered in that order.
fn visit_distinct(
    code_of: impl Fn(usize) -> u32,
    valid: &[bool],
    feed: Feed,
    mut visit: impl FnMut(usize, usize) -> Result<(), Overflow>,
) -> Result<(), Overflow> {
    let mut pairs: Vec<u64> = feed
        .selection
        .iter()
        .zip(feed.finest)
        .filter(|&(&row, _)| valid[row as usize])
        .map(|(&row, &group)| pair(group, code_of(row as usize)))
        .collect();
    visit_pairs(&mut pairs, &mut visit)?;
    let mut sets: FxMap<u32, Vec<u64>> = FxMap::default();
    sets.insert(0, pairs);
    for merge in feed.merges {
        let (Some(source), Some(&first)) = (sets.get(&merge.source), merge.parent_of.first())
        else {
            continue;
        };
        let mut pairs: Vec<u64> = source
            .iter()
            .map(|&child| {
                let group = (child >> 32) as u32;
                pair(
                    merge.parent_of[(group - merge.source) as usize],
                    child as u32,
                )
            })
            .collect();
        visit_pairs(&mut pairs, &mut visit)?;
        sets.insert(first, pairs);
    }
    Ok(())
}

/// Number that adds up.
trait Addend: Copy + Default {
    /// Sum of two numbers, an error when it does not hold.
    fn plus(self, other: Self) -> Result<Self, Overflow>;
}

impl Addend for i128 {
    fn plus(self, other: Self) -> Result<Self, Overflow> {
        self.checked_add(other).ok_or(Overflow)
    }
}

impl Addend for f64 {
    fn plus(self, other: Self) -> Result<Self, Overflow> {
        Ok(self + other)
    }
}

/// Adds the valid numbers of some rows to the sums of their groups, and
/// counts them; `addend` gives the number of a value as the sums add it.
fn add_sums<V: Copy, T: Addend>(
    (sums, counts): (&mut [T], &mut [u64]),
    (values, addend): (&[V], impl Fn(V) -> T),
    valid: &[bool],
    rows: &[u32],
    finest: &[u32],
) -> Result<(), Overflow> {
    for (&row, &group) in rows.iter().zip(finest) {
        if valid[row as usize] {
            let sum = &mut sums[group as usize];
            *sum = sum.plus(addend(values[row as usize]))?;
            counts[group as usize] += 1;
        }
    }
    Ok(())
}

/// Adds the valid exact numbers of some rows to the sums of their groups,
/// and counts them.
fn add_exact_sums(
    sums: (&mut [i128], &mut [u64]),
    values: &ExactValues,
    valid: &[bool],
    (rows, finest): (&[u32], &[u32]),
) -> Result<(), Overflow> {
    match values {
        ExactValues::Narrow(values) => add_sums(sums, (values, i128::from), valid, rows, finest),
        ExactValues::Wide(values) => add_sums(sums, (values, |value| value), valid, rows, finest),
    }
}

/// Adds the sums and the counts of each set of groups into those of the
/// coarser set.
fn merge_sums<T: Addend>(
    sums: &mut [T],
    counts: &mut [u64],
    merges: &[Merge],
) -> Result<(), Overflow> {
    for merge in merges {
        for (offset, &parent) in merge.parent_of.iter().enumerate() {
            let value = sums[merge.source as usize + offset];
            let sum = &mut sums[parent as usize];
            *sum = sum.plus(value)?;
        }
    }
    merge_counts(counts, merges);
    Ok(())
}

/// Adds each distinct valid number of each group once, and counts them.
///
/// Two texts of the dictionary can write one number (`1.0` and `1.00`):
/// `key` tells the numbers apart, and the pairs read a code per number.
fn sum_distinct<T: Addend, K: Eq + Hash>(
    value_of: impl Fn(usize) -> T,
    key: impl Fn(T) -> K,
    valid: &[bool],
    dictionary: &Dictionary,
    feed: Feed,
) -> Result<(Vec<T>, Vec<u64>), Overflow> {
    let mut index: FxMap<K, u32> = FxMap::default();
    let mut numbers = Vec::new();
    let number_of_text: Vec<u32> = dictionary
        .first_rows
        .iter()
        .map(|&row| {
            let value = value_of(row as usize);
            *index.entry(key(value)).or_insert_with(|| {
                numbers.push(value);
                (numbers.len() - 1) as u32
            })
        })
        .collect();
    let mut sums = vec![T::default(); feed.groups];
    let mut counts = vec![0u64; feed.groups];
    visit_distinct(
        |row| number_of_text[dictionary.codes.get(row) as usize],
        valid,
        feed,
        |group, number| {
            sums[group] = sums[group].plus(numbers[number])?;
            counts[group] += 1;
            Ok(())
        },
    )?;
    Ok((sums, counts))
}

/// Key of a float under `DISTINCT`: 0 and -0 are one value, and so are the
/// `NaN`.
fn float_key(value: f64) -> u64 {
    if value == 0.0 {
        0
    } else if value.is_nan() {
        f64::NAN.to_bits()
    } else {
        value.to_bits()
    }
}

/// Average of exact numbers, with `AVERAGE_DIGITS` more digits after the
/// point, rounded away from zero.
///
/// The division comes first: only an average that does not hold is an error.
fn average(sum: i128, count: u64) -> Result<i128, Overflow> {
    let count = i128::from(count);
    let factor = 10i128.pow(AVERAGE_DIGITS);
    // Below `count`, a word of 64 bits, the remainder holds once scaled.
    let remainder = (sum % count) * factor;
    let mut fraction = remainder / count;
    if (remainder % count).abs() * 2 >= count {
        fraction += remainder.signum();
    }
    (sum / count)
        .checked_mul(factor)
        .and_then(|whole| whole.checked_add(fraction))
        .ok_or(Overflow)
}

/// Percentage `part` makes of `whole`, two numbers at one scale, with
/// `decimals` digits after the point, rounded away from zero; `None` for a
/// whole of 0.
///
/// The division comes first, as for `average`: only a remainder that does
/// not hold once scaled, beyond 10^30, is an error.
fn exact_share(part: i128, whole: i128, decimals: u32) -> Result<Option<i128>, Overflow> {
    if whole == 0 {
        return Ok(None);
    }
    let factor = 10i128.checked_pow(decimals + 2).ok_or(Overflow)?;
    let remainder = (part % whole).checked_mul(factor).ok_or(Overflow)?;
    let mut fraction = remainder / whole;
    let rest = (remainder % whole).unsigned_abs();
    // Half of the whole or more, without doubling the rest beyond 128 bits.
    if rest != 0 && rest >= whole.unsigned_abs() - rest {
        fraction += part.signum() * whole.signum();
    }
    (part / whole)
        .checked_mul(factor)
        .and_then(|whole| whole.checked_add(fraction))
        .map(Some)
        .ok_or(Overflow)
}

/// Percentage float `part` makes of `whole`, with `decimals` digits after the
/// point, rounded away from zero, as a scaled integer; `None` for a whole of
/// 0, or a share that is not a finite number (`NaN`, infinite values).
fn float_share(part: f64, whole: f64, decimals: u32) -> Option<i128> {
    if whole == 0.0 {
        return None;
    }
    let share = (part / whole * 100.0 * 10f64.powi(decimals as i32)).round();
    // Beyond 128 bits, the cast would saturate: the share is not written.
    (share.is_finite() && share.abs() < 2f64.powi(126)).then_some(share as i128)
}

impl Extreme<'_> {
    /// Keeps a code in place of the best one so far, if it comes first in the
    /// order of the values, or last with `largest`. The ranks of the codes
    /// already kept keep their order when the dictionary gains values.
    fn keep(&self, best: &mut u32, code: u32) {
        let ranks = self.ranks;
        if code != NO_VALUE
            && (*best == NO_VALUE || (ranks[code as usize] > ranks[*best as usize]) == self.largest)
        {
            *best = code;
        }
    }
}

/// Key of the order of the values of a `GROUP_CONCAT`: a column of the result.
pub(crate) struct OrderKey<'a> {
    /// Code of each row in the dictionary of the column.
    pub codes: &'a Codes,
    /// Rank of each code, as `MIN` and `MAX` compare the values.
    pub ranks: &'a [u32],
    /// Validity of the cells of the column.
    pub valid: &'a [bool],
    /// Is the order descending?
    pub descending: bool,
}

impl OrderKey<'_> {
    /// Compares the keys of two rows: NULL first, then by rank, the whole
    /// order reversed when descending.
    fn compare(&self, a: usize, b: usize) -> Ordering {
        let key = |row: usize| self.valid[row].then(|| self.ranks[self.codes.get(row) as usize]);
        let order = key(a).cmp(&key(b));
        if self.descending {
            order.reverse()
        } else {
            order
        }
    }
}

/// Values a `GROUP_CONCAT` joins.
pub(crate) struct Joined<'a> {
    /// Engine, which gives the text of each value.
    pub engine: &'a Engine,
    /// What the measure asks.
    pub concat: &'a Concat,
    /// Code of each row in the dictionary of the level, which tells the values
    /// apart.
    pub codes: &'a Codes,
    /// Validity of the cells of the column of the level.
    pub valid: &'a [bool],
    /// Keys of the order of the values, the first one first.
    pub keys: Vec<OrderKey<'a>>,
}

/// Group of each finest group in each coarser set, in the order of the
/// merges: `coarser[set][finest]`. A coarser set is known by its first group,
/// the parent of the first group it merges, as in `visit_distinct`.
fn coarser_groups(merges: &[Merge]) -> Vec<Vec<u32>> {
    let mut sets: FxMap<u32, usize> = FxMap::default();
    let mut coarser: Vec<Vec<u32>> = Vec::with_capacity(merges.len());
    for merge in merges {
        let Some(&first) = merge.parent_of.first() else {
            continue;
        };
        let parent = |child: u32| merge.parent_of[(child - merge.source) as usize];
        let groups = if merge.source == 0 {
            (0..merge.parent_of.len() as u32).map(parent).collect()
        } else if let Some(&source) = sets.get(&merge.source) {
            coarser[source].iter().map(|&child| parent(child)).collect()
        } else {
            continue;
        };
        sets.insert(first, coarser.len());
        coarser.push(groups);
    }
    coarser
}

/// Text of a group of a `GROUP_CONCAT` under way.
#[derive(Default)]
struct Joining {
    /// Values met so far, those `OFFSET` skips included: without any, the
    /// group is NULL.
    met: u64,
    /// Values joined so far, with their separators.
    text: String,
    /// End of each value joined in the text, in bytes.
    ends: Vec<usize>,
    /// Values left out once the text is full.
    left_out: u64,
}

impl Joining {
    /// Joins a value, unless `OFFSET` skips it, `LIMIT` stops it, or the text
    /// is full.
    fn push(&mut self, value: &str, concat: &Concat) {
        let index = self.met;
        self.met += 1;
        if index < concat.offset
            || concat
                .limit
                .is_some_and(|limit| index - concat.offset >= limit)
        {
            return;
        }
        if self.left_out > 0 {
            self.left_out += 1;
            return;
        }
        let separator = if self.ends.is_empty() {
            ""
        } else {
            concat.separator.as_str()
        };
        if self.text.len() + separator.len() + value.len() > concat.max_bytes {
            self.left_out = 1;
            return;
        }
        self.text.push_str(separator);
        self.text.push_str(value);
        self.ends.push(self.text.len());
    }

    /// Text of the group, NULL without any value. A text that is full gives
    /// back the last values until the separator, `…` and the number of values
    /// left out hold in it; the mark alone when no value holds.
    fn finish(mut self, concat: &Concat) -> Option<Box<str>> {
        if self.met == 0 {
            return None;
        }
        if self.left_out > 0 {
            loop {
                let mark = format!("{CUT_MARK}({})", self.left_out);
                let end = self.ends.last().copied();
                let length =
                    end.map_or(mark.len(), |end| end + concat.separator.len() + mark.len());
                if length <= concat.max_bytes || end.is_none() {
                    self.text.truncate(end.unwrap_or(0));
                    if end.is_some() {
                        self.text.push_str(&concat.separator);
                    }
                    self.text.push_str(&mark);
                    break;
                }
                self.ends.pop();
                self.left_out += 1;
            }
        }
        Some(self.text.into_boxed_str())
    }
}

/// Joins the values of each group into one text (`GROUP_CONCAT`): its rows
/// whose value is not NULL, in the order of the keys, then of the rows, each
/// value once with `DISTINCT`.
fn join(joined: &Joined, feed: Feed) -> Vec<Option<Box<str>>> {
    let Joined {
        engine,
        concat,
        codes,
        valid,
        ref keys,
    } = *joined;
    let mut positions: Vec<u32> = (0..feed.selection.len() as u32)
        .filter(|&position| valid[feed.selection[position as usize] as usize])
        .collect();
    if !keys.is_empty() {
        // A stable sort: the values the keys tie keep the order of the rows.
        positions.sort_by(|&a, &b| {
            let rows = (
                feed.selection[a as usize] as usize,
                feed.selection[b as usize] as usize,
            );
            keys.iter()
                .map(|key| key.compare(rows.0, rows.1))
                .find(|order| order.is_ne())
                .unwrap_or(Ordering::Equal)
        });
    }
    let coarser = coarser_groups(feed.merges);
    let mut joinings: Vec<Joining> = (0..feed.groups).map(|_| Joining::default()).collect();
    let mut seen: FxSet<u64> = FxSet::default();
    for position in positions {
        let row = feed.selection[position as usize];
        let value = engine.level_value(concat.level, row).unwrap_or_default();
        let finest = feed.finest[position as usize];
        let groups = coarser.iter().map(|groups| groups[finest as usize]);
        for group in iter::once(finest).chain(groups) {
            if concat.distinct && !seen.insert(pair(group, codes.get(row as usize))) {
                continue;
            }
            joinings[group as usize].push(value, concat);
        }
    }
    joinings
        .into_iter()
        .map(|joining| joining.finish(concat))
        .collect()
}

/// Extends the states of the finest groups to all the groups, each new one
/// set to `value`. Exactly: the states of a table, which may hold millions of
/// groups, keep no room beyond them (a WebAssembly module holds 4 GB at most).
fn widen<T: Clone>(states: &mut Vec<T>, groups: usize, value: T) {
    states.reserve_exact(groups.saturating_sub(states.len()));
    states.resize(groups, value);
}

/// Extends the states of the finest groups to the groups found since, each
/// new one set to `value`, by the steps of the arrays that follow the rows
/// (`prisme_store::growth`).
fn widen_by_steps<T: Clone>(states: &mut Vec<T>, groups: usize, value: T) {
    growth::reserve(states, groups.saturating_sub(states.len()));
    states.resize(groups, value);
}

/// States of the finest groups of a measure that adds up, which the rows
/// read later add to.
#[derive(Debug, Clone)]
pub(crate) enum Partial {
    /// Counts (`COUNT`).
    Count(Vec<u64>),
    /// Sums of exact numbers, scaled to `scale`, and number of values added
    /// (`SUM`, `AVG`).
    Exact {
        /// Sum of each group.
        sums: Vec<i128>,
        /// Number of values added in each group.
        counts: Vec<u64>,
        /// Number of digits after the point.
        scale: u32,
    },
    /// Sums of floats, and number of values added (`SUM`, `AVG`).
    Float {
        /// Sum of each group.
        sums: Vec<f64>,
        /// Number of values added in each group.
        counts: Vec<u64>,
    },
    /// Code of the value each group keeps (`MIN`, `MAX`), `NO_VALUE` without
    /// one.
    Extreme(Vec<u32>),
}

impl Partial {
    /// States of no group of the measure that reads `input`; `None` for one
    /// that does not add up: its distinct values, its texts.
    pub(crate) fn of(input: &Input) -> Option<Self> {
        match input {
            Input::Rows | Input::Cells(_) => Some(Partial::Count(Vec::new())),
            Input::Exact(numbers, _) => Some(Partial::Exact {
                sums: Vec::new(),
                counts: Vec::new(),
                scale: numbers.scale,
            }),
            Input::Float(..) => Some(Partial::Float {
                sums: Vec::new(),
                counts: Vec::new(),
            }),
            Input::Average(input) => Partial::of(input),
            Input::Extreme(_) => Some(Partial::Extreme(Vec::new())),
            Input::Distinct(..)
            | Input::DistinctExact(..)
            | Input::DistinctFloat(..)
            | Input::Joined(_) => None,
        }
    }

    /// Scale of the sums of exact numbers: rows of a finer scale cannot add
    /// to them.
    pub(crate) fn scale(&self) -> Option<u32> {
        match self {
            Partial::Exact { scale, .. } => Some(*scale),
            _ => None,
        }
    }

    /// Adds rows to the states of the first `groups` groups.
    ///
    /// # Arguments
    ///
    /// - `input`: values of the measure, that of the states;
    /// - `rows`: rows added;
    /// - `finest`: finest group of each row, below `groups`.
    ///
    /// # Panics
    ///
    /// If the input is not the one of the states.
    pub(crate) fn add(
        &mut self,
        input: &Input,
        rows: &[u32],
        finest: &[u32],
        groups: usize,
    ) -> Result<(), Overflow> {
        match (self, input) {
            (partial, Input::Average(input)) => partial.add(input, rows, finest, groups)?,
            (Partial::Count(counts), Input::Rows) => {
                widen_by_steps(counts, groups, 0);
                for &group in finest {
                    counts[group as usize] += 1;
                }
            }
            (Partial::Count(counts), Input::Cells(valid)) => {
                widen_by_steps(counts, groups, 0);
                for (&row, &group) in rows.iter().zip(finest) {
                    counts[group as usize] += u64::from(valid[row as usize]);
                }
            }
            (Partial::Exact { sums, counts, .. }, Input::Exact(numbers, valid)) => {
                widen_by_steps(sums, groups, 0);
                widen_by_steps(counts, groups, 0);
                add_exact_sums((sums, counts), &numbers.values, valid, (rows, finest))?;
            }
            (Partial::Float { sums, counts }, Input::Float(numbers, valid)) => {
                widen_by_steps(sums, groups, 0.0);
                widen_by_steps(counts, groups, 0);
                let values = (numbers.values.as_slice(), |value| value);
                add_sums((sums, counts), values, valid, rows, finest)?;
            }
            (Partial::Extreme(best), Input::Extreme(extreme)) => {
                widen_by_steps(best, groups, NO_VALUE);
                for (&row, &group) in rows.iter().zip(finest) {
                    if extreme.valid[row as usize] {
                        extreme.keep(
                            &mut best[group as usize],
                            extreme.dictionary.codes.get(row as usize),
                        );
                    }
                }
            }
            _ => panic!("states of another measure"),
        }
        Ok(())
    }

    /// States of all the groups, those of the finest groups first, the coarser
    /// sets merged from them; averages divided once merged.
    ///
    /// # Arguments
    ///
    /// - `input`: values of the measure, that of the states;
    /// - `groups`: number of groups, all sets included;
    /// - `merges`: merges of the sets of groups, in their order.
    ///
    /// # Panics
    ///
    /// If the input is not the one of the states.
    pub(crate) fn state(
        self,
        input: &Input,
        groups: usize,
        merges: &[Merge],
    ) -> Result<State, Overflow> {
        let state = match self {
            Partial::Count(mut counts) => {
                widen(&mut counts, groups, 0);
                merge_counts(&mut counts, merges);
                State::Count(counts)
            }
            Partial::Exact {
                mut sums,
                mut counts,
                scale,
            } => {
                widen(&mut sums, groups, 0);
                widen(&mut counts, groups, 0);
                merge_sums(&mut sums, &mut counts, merges)?;
                State::Exact {
                    sums,
                    counts,
                    scale,
                }
            }
            Partial::Float {
                mut sums,
                mut counts,
            } => {
                widen(&mut sums, groups, 0.0);
                widen(&mut counts, groups, 0);
                merge_sums(&mut sums, &mut counts, merges)?;
                State::Float { sums, counts }
            }
            Partial::Extreme(mut best) => {
                let Input::Extreme(extreme) = input else {
                    panic!("states of another measure");
                };
                widen(&mut best, groups, NO_VALUE);
                for merge in merges {
                    for (offset, &parent) in merge.parent_of.iter().enumerate() {
                        let code = best[merge.source as usize + offset];
                        extreme.keep(&mut best[parent as usize], code);
                    }
                }
                let first_rows = &extreme.dictionary.first_rows;
                let rows = best
                    .into_iter()
                    .map(|code| first_rows.get(code as usize).copied().unwrap_or(NO_VALUE))
                    .collect();
                State::Cells {
                    level: extreme.level,
                    rows,
                }
            }
        };
        match input {
            Input::Average(_) => state.averaged(),
            _ => Ok(state),
        }
    }
}

/// Computes the states of a measure over the selected rows.
///
/// # Arguments
///
/// - `selection`: rows taken into account;
/// - `finest`: finest group of each selected row;
/// - `groups`: number of groups, all sets included;
/// - `merges`: merges of the sets of groups, in their order.
pub(crate) fn accumulate(
    input: &Input,
    selection: &[u32],
    finest: &[u32],
    groups: usize,
    merges: &[Merge],
) -> Result<State, Overflow> {
    if let Some(mut partial) = Partial::of(input) {
        partial.add(input, selection, finest, groups)?;
        return partial.state(input, groups, merges);
    }
    let feed = Feed {
        selection,
        finest,
        groups,
        merges,
    };
    match *input {
        Input::Distinct(codes, valid) => {
            let mut counts = vec![0u64; groups];
            visit_distinct(
                |row| codes.get(row),
                valid,
                feed,
                |group, _| {
                    counts[group] += 1;
                    Ok(())
                },
            )?;
            Ok(State::Count(counts))
        }
        Input::DistinctExact(numbers, valid, dictionary) => {
            let (sums, counts) = sum_distinct(
                |row| numbers.values.get(row),
                |value| value,
                valid,
                dictionary,
                feed,
            )?;
            Ok(State::Exact {
                sums,
                counts,
                scale: numbers.scale,
            })
        }
        Input::DistinctFloat(numbers, valid, dictionary) => {
            let (sums, counts) = sum_distinct(
                |row| numbers.values[row],
                float_key,
                valid,
                dictionary,
                feed,
            )?;
            Ok(State::Float { sums, counts })
        }
        Input::Average(ref input) => {
            accumulate(input, selection, finest, groups, merges)?.averaged()
        }
        Input::Joined(ref joined) => Ok(State::Texts(join(joined, feed))),
        Input::Rows | Input::Cells(_) | Input::Exact(..) | Input::Float(..) | Input::Extreme(_) => {
            unreachable!("a measure that adds up keeps its partial states")
        }
    }
}

impl State {
    /// Divides the sums by their number of values.
    fn averaged(self) -> Result<State, Overflow> {
        match self {
            State::Exact {
                sums,
                counts,
                scale,
            } => {
                let scale = scale + AVERAGE_DIGITS;
                // Beyond, the digits after the point do not hold on 128 bits.
                10i128.checked_pow(scale).ok_or(Overflow)?;
                let sums = sums
                    .iter()
                    .zip(&counts)
                    .map(|(&sum, &count)| {
                        if count == 0 {
                            Ok(0)
                        } else {
                            average(sum, count)
                        }
                    })
                    .collect::<Result<_, _>>()?;
                Ok(State::Exact {
                    sums,
                    counts,
                    scale,
                })
            }
            State::Float { sums, counts } => {
                let sums = sums
                    .iter()
                    .zip(&counts)
                    .map(|(&sum, &count)| sum / count as f64)
                    .collect();
                Ok(State::Float { sums, counts })
            }
            state => Ok(state),
        }
    }

    /// Value of the measure for `group`.
    pub fn value(&self, group: u32) -> Value<'_> {
        let group = group as usize;
        match self {
            State::Count(counts) => Value::Count(counts[group]),
            State::Exact { counts, .. } | State::Float { counts, .. } if counts[group] == 0 => {
                Value::Null
            }
            State::Exact { sums, scale, .. } => Value::Exact(sums[group], *scale),
            State::Float { sums, .. } => Value::Float(sums[group]),
            State::Cells { level, rows } => match rows[group] {
                NO_VALUE => Value::Null,
                row => Value::Cell(*level, row),
            },
            State::Texts(texts) => texts[group].as_deref().map_or(Value::Null, Value::Text),
            State::Shares { shares, decimals } => {
                shares[group].map_or(Value::Null, |share| Value::Share(share, *decimals))
            }
        }
    }

    /// Zero, written as the values of the measure are: that of a count, or of a
    /// sum at its scale; NULL for values that are not numbers.
    pub fn zero(&self) -> Value<'static> {
        match self {
            State::Count(_) => Value::Count(0),
            State::Exact { scale, .. } => Value::Exact(0, *scale),
            State::Float { .. } => Value::Float(0.0),
            _ => Value::Null,
        }
    }

    /// Shares of the values of the measure (`ShowAs`), in percent, scaled to
    /// `decimals` and rounded away from zero: the value of each group divided
    /// by that of the group `totals` gives for it. A value or a total that is
    /// NULL, or a total of 0, gives NULL; an average divides by the average of
    /// its total. `None` for values that do not add up: those of a level and
    /// texts.
    pub fn shares(&self, totals: &[u32], decimals: u32) -> Result<Option<State>, Overflow> {
        let total = |group: usize| totals[group] as usize;
        let shares = match self {
            State::Count(counts) => (0..counts.len())
                .map(|group| {
                    let whole = i128::from(counts[total(group)]);
                    exact_share(i128::from(counts[group]), whole, decimals)
                })
                .collect::<Result<_, _>>()?,
            State::Exact { sums, counts, .. } => (0..sums.len())
                .map(|group| match (counts[group], counts[total(group)]) {
                    (0, _) | (_, 0) => Ok(None),
                    _ => exact_share(sums[group], sums[total(group)], decimals),
                })
                .collect::<Result<_, _>>()?,
            State::Float { sums, counts } => (0..sums.len())
                .map(|group| match (counts[group], counts[total(group)]) {
                    (0, _) | (_, 0) => None,
                    _ => float_share(sums[group], sums[total(group)], decimals),
                })
                .collect(),
            State::Cells { .. } | State::Texts(_) | State::Shares { .. } => return Ok(None),
        };
        Ok(Some(State::Shares { shares, decimals }))
    }

    /// Longest text of the values of the measure in each of `columns` sets
    /// of cells: `cells` gives the group and the set of each cell to read.
    ///
    /// The text of a count or of an exact number grows with its magnitude
    /// (`Value::length`): the smallest and the largest values of a set give
    /// its longest text. Floats are measured one by one, and cells until their
    /// set reaches the longest text of their level (`Engine::longest_text`):
    /// no other cell of the set can be longer.
    pub fn longest(&self, engine: &Engine, cells: &[(u32, u32)], columns: usize) -> Vec<Longest> {
        let length = |value: Value<'_>| value.length(engine).unwrap_or(0);
        let mut longest = vec![Longest::default(); columns];
        match self {
            State::Count(counts) => {
                let mut largest = vec![None; columns];
                for &(group, column) in cells {
                    let count = &mut largest[column as usize];
                    *count = (*count).max(Some(counts[group as usize]));
                }
                for (longest, largest) in longest.iter_mut().zip(largest) {
                    longest.text = largest.map_or(0, |count| length(Value::Count(count)));
                }
            }
            State::Exact {
                sums,
                counts,
                scale,
            } => {
                let mut bounds: Vec<Option<(i128, i128)>> = vec![None; columns];
                for &(group, column) in cells {
                    let (group, column) = (group as usize, column as usize);
                    if counts[group] == 0 {
                        longest[column].null = true;
                        continue;
                    }
                    let sum = sums[group];
                    bounds[column] = Some(
                        bounds[column]
                            .map_or((sum, sum), |(low, high)| (low.min(sum), high.max(sum))),
                    );
                }
                for (longest, bounds) in longest.iter_mut().zip(bounds) {
                    longest.text = bounds.map_or(0, |(low, high)| {
                        length(Value::Exact(low, *scale)).max(length(Value::Exact(high, *scale)))
                    });
                }
            }
            State::Float { sums, counts } => {
                for &(group, column) in cells {
                    let (group, longest) = (group as usize, &mut longest[column as usize]);
                    match counts[group] {
                        0 => longest.null = true,
                        _ => {
                            longest.text = longest.text.max(prisme_store::float_length(sums[group]))
                        }
                    }
                }
            }
            State::Cells { level, rows } => {
                let bound = engine.longest_text(*level);
                for &(group, column) in cells {
                    let longest = &mut longest[column as usize];
                    match rows[group as usize] {
                        NO_VALUE => longest.null = true,
                        _ if longest.text >= bound => {}
                        row => longest.text = longest.text.max(length(Value::Cell(*level, row))),
                    }
                }
            }
            State::Texts(texts) => {
                for &(group, column) in cells {
                    let longest = &mut longest[column as usize];
                    match &texts[group as usize] {
                        None => longest.null = true,
                        Some(text) => longest.text = longest.text.max(text.chars().count()),
                    }
                }
            }
            State::Shares { shares, decimals } => {
                let mut bounds: Vec<Option<(i128, i128)>> = vec![None; columns];
                for &(group, column) in cells {
                    let column = column as usize;
                    match shares[group as usize] {
                        None => longest[column].null = true,
                        Some(share) => {
                            bounds[column] =
                                Some(bounds[column].map_or((share, share), |(low, high)| {
                                    (low.min(share), high.max(share))
                                }));
                        }
                    }
                }
                for (longest, bounds) in longest.iter_mut().zip(bounds) {
                    longest.text = bounds.map_or(0, |(low, high)| {
                        length(Value::Share(low, *decimals))
                            .max(length(Value::Share(high, *decimals)))
                    });
                }
            }
        }
        longest
    }
}

#[cfg(test)]
mod tests {
    use prisme_store::Store;

    use super::*;

    /// Engine without a column: it writes the numbers of a measure.
    fn no_engine() -> Engine {
        Engine::new(Store::new(0), Vec::new())
    }

    #[test]
    fn the_length_of_a_value_is_that_of_its_text() {
        let engine = no_engine();
        for value in [
            Value::Empty,
            Value::Null,
            Value::Count(0),
            Value::Count(9),
            Value::Count(10),
            Value::Count(u64::MAX),
            Value::Exact(0, 0),
            Value::Exact(-5, 3),
            Value::Exact(123_456, 2),
            Value::Exact(i128::MIN, 0),
            Value::Exact(i128::MAX, 38),
            Value::Float(-0.5),
            Value::Float(1e300),
            Value::Float(f64::NAN),
            Value::Share(0, 0),
            Value::Share(-1_250, 2),
            Value::Share(100_000_000, 6),
        ] {
            assert_eq!(
                value.length(&engine),
                value.text(&engine).map(|text| text.chars().count()),
                "{value:?}"
            );
        }
    }

    #[test]
    fn a_share_ends_with_a_narrow_no_break_space_and_a_percent_sign() {
        let engine = no_engine();
        assert_eq!(
            Value::Share(125, 1).text(&engine).as_deref(),
            Some("12.5\u{202F}%")
        );
        assert_eq!(
            Value::Share(-3, 0).text(&engine).as_deref(),
            Some("-3\u{202F}%")
        );
    }

    #[test]
    fn an_exact_share_is_rounded_away_from_zero() {
        // 1 / 8 = 12.5 %.
        assert_eq!(exact_share(1, 8, 0), Ok(Some(13)));
        assert_eq!(exact_share(-1, 8, 0), Ok(Some(-13)));
        assert_eq!(exact_share(1, -8, 0), Ok(Some(-13)));
        assert_eq!(exact_share(1, 8, 1), Ok(Some(125)));
        assert_eq!(exact_share(1, 3, 2), Ok(Some(3_333)));
        assert_eq!(exact_share(2, 3, 2), Ok(Some(6_667)));
        assert_eq!(exact_share(3, 2, 0), Ok(Some(150)));
        assert_eq!(exact_share(0, 5, 0), Ok(Some(0)));
        assert_eq!(exact_share(5, 0, 0), Ok(None));
        // Large numbers divide first: only a remainder beyond 10^30 does not
        // hold once scaled.
        assert_eq!(exact_share(i128::MAX, i128::MAX, 6), Ok(Some(100_000_000)));
        assert_eq!(
            exact_share(10i128.pow(30), 4 * 10i128.pow(30), 0),
            Ok(Some(25))
        );
        assert_eq!(exact_share(i128::MAX / 2, i128::MAX, 0), Err(Overflow));
    }

    #[test]
    fn a_float_share_is_rounded_away_from_zero_and_null_when_not_finite() {
        assert_eq!(float_share(1.0, 8.0, 0), Some(13));
        assert_eq!(float_share(-1.0, 8.0, 0), Some(-13));
        assert_eq!(float_share(1.0, 3.0, 2), Some(3_333));
        assert_eq!(float_share(1.0, 0.0, 0), None);
        assert_eq!(float_share(f64::NAN, 1.0, 0), None);
        assert_eq!(float_share(f64::INFINITY, 1.0, 0), None);
    }

    #[test]
    fn shares_divide_each_group_by_its_total_and_leave_null_alone() {
        // Groups 0 and 1, and their total, group 2.
        let totals = [2, 2, 2];
        let counts = State::Count(vec![1, 3, 4]);
        let State::Shares { shares, decimals } = counts.shares(&totals, 0).unwrap().unwrap() else {
            panic!("shares");
        };
        assert_eq!((shares, decimals), (vec![Some(25), Some(75), Some(100)], 0));
        // A value without any number, or a total without any, gives NULL.
        let sums = State::Exact {
            sums: vec![0, 150, 150],
            counts: vec![0, 1, 1],
            scale: 2,
        };
        let shares = sums.shares(&totals, 1).unwrap().unwrap();
        assert_eq!(
            [0, 1, 2].map(|group| shares.value(group)),
            [Value::Null, Value::Share(1_000, 1), Value::Share(1_000, 1)]
        );
        let zero = State::Exact {
            sums: vec![5, -5, 0],
            counts: vec![1, 1, 2],
            scale: 0,
        };
        let shares = zero.shares(&totals, 0).unwrap().unwrap();
        assert_eq!(shares.value(0), Value::Null);
        // Values of a level do not add up.
        let cells = State::Cells {
            level: Level::from(0),
            rows: vec![0, 1, 0],
        };
        assert!(cells.shares(&totals, 0).unwrap().is_none());
    }

    /// Groups 0 and 1 merge into group 2.
    fn merges() -> Vec<Merge> {
        vec![Merge {
            source: 0,
            parent_of: vec![2, 2],
        }]
    }

    #[test]
    fn counts_merge_into_the_coarser_groups() {
        let valid = [true, false, true];
        let state =
            accumulate(&Input::Cells(&valid), &[0, 1, 2], &[0, 0, 1], 3, &merges()).unwrap();
        let values: Vec<_> = (0..3).map(|group| state.value(group)).collect();
        assert_eq!(values, [Value::Count(1), Value::Count(1), Value::Count(2)]);
        let state = accumulate(&Input::Rows, &[0, 1, 2], &[0, 0, 1], 3, &merges()).unwrap();
        assert_eq!(state.value(2), Value::Count(3));
    }

    #[test]
    fn distinct_values_are_counted_again_in_the_coarser_groups() {
        // Codes 0, 1, 0 and a NULL (code 2, not valid): group 0 holds 0,
        // group 1 holds 1, 0 and NULL; group 2 merges them.
        let codes = Codes::from(vec![0, 1, 0, 2]);
        let valid = [true, true, true, false];
        let state = accumulate(
            &Input::Distinct(&codes, &valid),
            &[0, 1, 2, 3],
            &[0, 1, 1, 1],
            3,
            &merges(),
        )
        .unwrap();
        let values: Vec<_> = (0..3).map(|group| state.value(group)).collect();
        assert_eq!(values, [Value::Count(1), Value::Count(2), Value::Count(2)]);
    }

    #[test]
    fn a_set_merged_twice_feeds_both_coarser_sets() {
        // Set {0, 1} merges into {2, 3}, then again into {4}: the second
        // merge reads the pairs of the first set, not those of {2, 3}.
        let merges = [
            Merge {
                source: 0,
                parent_of: vec![2, 3],
            },
            Merge {
                source: 0,
                parent_of: vec![4, 4],
            },
        ];
        let codes = Codes::from(vec![7, 7, 8]);
        let valid = [true; 3];
        let state = accumulate(
            &Input::Distinct(&codes, &valid),
            &[0, 1, 2],
            &[0, 1, 1],
            5,
            &merges,
        )
        .unwrap();
        let values: Vec<_> = (0..5).map(|group| state.value(group)).collect();
        assert_eq!(values, [1, 2, 1, 2, 2].map(Value::Count),);
    }

    #[test]
    fn a_sum_without_a_value_is_null() {
        let numbers = Exact {
            values: ExactValues::from(vec![1250, 0, 325]),
            scale: 2,
        };
        let valid = [true, false, true];
        let state = accumulate(
            &Input::Exact(&numbers, &valid),
            &[0, 1, 2],
            &[0, 1, 0],
            3,
            &merges(),
        )
        .unwrap();
        assert_eq!(state.value(0), Value::Exact(1575, 2));
        assert_eq!(state.value(1), Value::Null);
        assert_eq!(state.value(2), Value::Exact(1575, 2));
        assert_eq!(state.value(0).text(&no_engine()).as_deref(), Some("15.75"));
    }

    #[test]
    fn an_exact_sum_beyond_128_bits_is_an_error() {
        let numbers = Exact {
            values: ExactValues::from(vec![i128::MAX, 1]),
            scale: 0,
        };
        let valid = [true, true];
        // In the same group, then only when merging.
        for finest in [[0, 0], [0, 1]] {
            let result = accumulate(
                &Input::Exact(&numbers, &valid),
                &[0, 1],
                &finest,
                3,
                &merges(),
            );
            assert_eq!(result.unwrap_err(), Overflow);
        }
    }

    #[test]
    fn floats_add_up_as_double() {
        let numbers = Approx {
            values: vec![0.1, 0.2],
        };
        let valid = [true, true];
        let state = accumulate(
            &Input::Float(&numbers, &valid),
            &[0, 1],
            &[0, 1],
            3,
            &merges(),
        )
        .unwrap();
        assert_eq!(state.value(2), Value::Float(0.1 + 0.2));
        assert_eq!(
            state.value(2).text(&no_engine()).as_deref(),
            Some("0.30000000000000004")
        );
    }

    #[test]
    fn distinct_numbers_are_told_apart_by_value_and_added_again_when_merging() {
        // 1.0 and 1.00 are one number, in one group as across two groups;
        // the NULL (code 3, not valid) is left out.
        let numbers = Exact {
            values: ExactValues::from(vec![100, 100, 200, 0]),
            scale: 2,
        };
        let valid = [true, true, true, false];
        let dictionary = Dictionary {
            codes: Codes::from(vec![0, 1, 2, 3]),
            first_rows: vec![0, 1, 2, 3],
        };
        let input = Input::DistinctExact(&numbers, &valid, &dictionary);
        let state = accumulate(&input, &[0, 1, 2, 3], &[0, 0, 1, 1], 3, &merges()).unwrap();
        let values: Vec<_> = (0..3).map(|group| state.value(group)).collect();
        assert_eq!(values, [100, 200, 300].map(|sum| Value::Exact(sum, 2)));
        let state = accumulate(&input, &[0, 1, 2, 3], &[0, 1, 0, 1], 3, &merges()).unwrap();
        let values: Vec<_> = (0..3).map(|group| state.value(group)).collect();
        assert_eq!(values, [300, 100, 300].map(|sum| Value::Exact(sum, 2)));
    }

    #[test]
    fn distinct_floats_take_zero_and_nan_once() {
        let numbers = Approx {
            values: vec![0.0, -0.0, 1.5, f64::NAN, f64::NAN],
        };
        let valid = [true; 5];
        let dictionary = Dictionary {
            codes: Codes::from(vec![0, 1, 2, 3, 3]),
            first_rows: vec![0, 1, 2, 3],
        };
        let input = Input::DistinctFloat(&numbers, &valid, &dictionary);
        let state = accumulate(&input, &[0, 1, 2], &[0, 0, 0], 3, &merges()).unwrap();
        assert_eq!(state.value(0), Value::Float(1.5));
        let average = Input::Average(Box::new(input));
        let state = accumulate(&average, &[0, 1, 2], &[0, 0, 0], 3, &merges()).unwrap();
        assert_eq!(state.value(2), Value::Float(0.75));
        let state = accumulate(&average, &[3, 4], &[0, 0], 3, &merges()).unwrap();
        let Value::Float(value) = state.value(2) else {
            panic!("a float");
        };
        assert!(value.is_nan());
    }

    #[test]
    fn an_average_of_exact_numbers_has_four_more_digits_rounded_away_from_zero() {
        assert_eq!(average(3, 2), Ok(15_000));
        assert_eq!(average(5, 3), Ok(16_667));
        assert_eq!(average(-5, 3), Ok(-16_667));
        assert_eq!(average(1, 32), Ok(313));
        assert_eq!(average(-1, 32), Ok(-313));
        assert_eq!(average(i128::MAX, 1), Err(Overflow));
        // The sum holds, and so does its average, whatever the number of values.
        assert_eq!(
            average(i128::MAX, 10_000),
            Ok(i128::MAX / 10_000 * 10_000 + i128::MAX % 10_000)
        );
    }

    #[test]
    fn a_total_averages_the_values_of_its_group_and_not_the_averages() {
        let numbers = Exact {
            values: ExactValues::from(vec![1, 2, 6]),
            scale: 0,
        };
        let valid = [true; 3];
        let input = Input::Average(Box::new(Input::Exact(&numbers, &valid)));
        let state = accumulate(&input, &[0, 1, 2], &[0, 0, 1], 3, &merges()).unwrap();
        let values: Vec<_> = (0..3).map(|group| state.value(group)).collect();
        assert_eq!(
            values,
            [15_000, 60_000, 30_000].map(|average| Value::Exact(average, 4))
        );

        let numbers = Approx {
            values: vec![1.0, 2.0, 6.0],
        };
        let input = Input::Average(Box::new(Input::Float(&numbers, &valid)));
        let state = accumulate(&input, &[0, 1, 2], &[0, 0, 1], 3, &merges()).unwrap();
        assert_eq!(state.value(2), Value::Float(3.0));
    }

    #[test]
    fn an_average_without_a_value_is_null() {
        let exact = Exact {
            values: ExactValues::from(vec![0]),
            scale: 2,
        };
        let float = Approx { values: vec![0.0] };
        let valid = [false];
        for input in [Input::Exact(&exact, &valid), Input::Float(&float, &valid)] {
            let input = Input::Average(Box::new(input));
            let state = accumulate(&input, &[0], &[0], 3, &merges()).unwrap();
            assert_eq!(state.value(2), Value::Null);
        }
    }

    #[test]
    fn an_average_beyond_38_digits_after_the_point_is_an_error() {
        let valid = [true];
        for (scale, result) in [(34, true), (35, false)] {
            let numbers = Exact {
                values: ExactValues::from(vec![1]),
                scale,
            };
            let input = Input::Average(Box::new(Input::Exact(&numbers, &valid)));
            let state = accumulate(&input, &[0], &[0], 3, &merges());
            assert_eq!(state.is_ok(), result, "scale {scale}");
        }
    }

    #[test]
    fn extremes_keep_the_cell_of_each_group_and_merge() {
        // Ranks by code: 1, 3, 0, 2; the NULL (code 4, not valid) is left out,
        // although its rank comes first.
        let dictionary = Dictionary {
            codes: Codes::from(vec![0, 1, 2, 3, 4]),
            first_rows: vec![0, 1, 2, 3, 4],
        };
        let ranks = [2, 3, 1, 4, 0];
        let valid = [true, true, true, true, false];
        let extreme = |largest| {
            Input::Extreme(Extreme {
                level: Level::from(7),
                dictionary: &dictionary,
                ranks: &ranks,
                valid: &valid,
                largest,
            })
        };
        let selection = [0, 1, 2, 3, 4];
        let finest = [0, 0, 1, 1, 1];
        let state =
            |largest| accumulate(&extreme(largest), &selection, &finest, 3, &merges()).unwrap();
        /// Values of the three groups.
        fn values(state: &State) -> [Value<'_>; 3] {
            [0, 1, 2].map(|group| state.value(group))
        }
        let cell = |row| Value::Cell(Level::from(7), row);
        assert_eq!(values(&state(false)), [0, 2, 2].map(cell));
        assert_eq!(values(&state(true)), [1, 3, 3].map(cell));

        let state = accumulate(&extreme(false), &[4], &[0], 3, &merges()).unwrap();
        assert_eq!(state.value(2), Value::Null);
    }
}
