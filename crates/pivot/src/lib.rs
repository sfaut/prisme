//! Engine of the Pivoteur, the pivot table under the result grid: groups the
//! rows of a result by the values of its levels, computes its measures with
//! every subtotal and total, then lays out the table, which the page reads
//! window by window.
//!
//! First slice of the lot 1 of its specification: a level is a column of the
//! result, its value as it is or what a precision keeps of its dates (`dates`);
//! the measures are `COUNT(*)`, `COUNT(col)`, `SUM(col)`, `AVG(col)`,
//! `MIN(col)` and `MAX(col)`, in ANSI SQL, and `COUNT`, `SUM` and `AVG` of
//! `DISTINCT col`; `COUNT(DISTINCT col)`, `MIN(col)` and `MAX(col)` read the
//! values of a level, hence the periods of a precision too. `GROUP_CONCAT(col)`,
//! of MariaDB, brought forward from the lot 3, joins the values of a level into
//! one text (`Concat`). A count, a sum or an average can show the share each
//! value makes of its row or column total (`ShowAs`). The lines and the
//! columns follow their labels or the values
//! of a measure (`Order`), the lines take a form, and each axis shows the totals
//! it is given (`Layout`). A level of numbers can group them into classes
//! (`classes`), and a level of dates or of classes can show those without a row
//! (`absent`). Filters keep rows, by a list of values or a condition
//! on a column, at a precision of its dates, or on a measure at a level
//! (`filters`). The dialect of the Pivoteur, with its expressions, comes with the
//! next slices. What a table asks is a `Request` (`request`); the values of a
//! column are compared in their order (`ranking`).
//!
//! The rows of a result reach the engine as the page receives them: they are
//! appended to its store (`Engine::store_mut`), then taken into account
//! (`Engine::grow`). The forms already derived from the columns (dictionaries,
//! numbers, date levels) then read only the new rows, as a table is to follow
//! the reception (`docs/reference/PERFORMANCES.md`, chapter 17). The engine keeps the
//! finest groups and the states of the last table it updates
//! (`Engine::update`), and its next update of the same table adds only the
//! rows taken in since.
//!
//! The crate does not depend on its target: its tests run natively, and the
//! Worker of the page runs it compiled to WebAssembly (`crates/web-engine`).

mod absent;
mod classes;
mod dates;
mod filters;
mod groups;
mod measures;
mod ranking;
mod request;
mod table;

use std::cell::OnceCell;

use prisme_store::{Approx, Bounds, Dictionary, Encoder, Exact, NumberError, Store, TextColumn};

use crate::absent::AbsentNodes;
pub use crate::absent::{EmptyValue, Filling, MOST_ABSENT};
use crate::classes::Extent;
pub use crate::classes::{Classes, Decimal, MOST_CLASSES};
use crate::dates::DerivedLevel;
pub use crate::dates::{Instant, Part, Precision, Slice, Unit};
pub use crate::filters::{Comparison, Filter, Test};
pub use crate::measures::Value;
use crate::measures::{Extreme, Input, Joined, OrderKey, Overflow, Partial, SortKey, State};
use crate::ranking::{Ranking, rank_numbers, rank_texts};
pub use crate::request::{
    AxisOrder, Concat, ConcatKey, Error, Family, Form, Layout, Level, MAX_SHARE_DECIMALS, Measure,
    Order, Request, ShowAs, Totals, ValueOrder,
};
pub use crate::table::{Header, Label, Line, Table, TextLengths};

/// Numbers of a column, read by its family.
enum Numbers {
    /// Exact numbers.
    Exact(Exact),
    /// Floats.
    Float(Approx),
}

impl Numbers {
    /// Reads the numbers of the rows of a column after those already read, up
    /// to `end`, excluded.
    fn extend(&mut self, cells: &TextColumn, end: usize) -> Result<(), NumberError> {
        match self {
            Numbers::Exact(numbers) => numbers.extend(cells, end),
            Numbers::Float(numbers) => numbers.extend(cells, end),
        }
    }
}

/// Shares of the values of measure `measure` (`ShowAs`): each group divided
/// by the group of its total, which `total` gives from the nodes of the rows
/// and of the columns of the group.
fn shares(
    state: &State,
    groups: &groups::Groups,
    measure: usize,
    decimals: u8,
    total: impl Fn(u32, u32) -> (u32, u32),
) -> Result<State, Error> {
    if decimals > MAX_SHARE_DECIMALS {
        return Err(Error::Share { measure });
    }
    // Every row of a group falls into its total: the total holds it.
    let totals: Vec<u32> = groups
        .pairs()
        .iter()
        .map(|&(row, column)| {
            let (row, column) = total(row, column);
            groups.find(row, column).expect("group of a total")
        })
        .collect();
    match state.shares(&totals, u32::from(decimals)) {
        Ok(Some(shares)) => Ok(shares),
        Ok(None) => Err(Error::Share { measure }),
        Err(Overflow) => Err(Error::Overflow { measure }),
    }
}

/// State of the last table an update computed, kept to add the rows taken in
/// since to its finest groups and to the states of its measures.
struct Accumulation {
    /// Request of the table.
    request: Request,
    /// Version of the rows kept by the filter of the grid that the table read.
    kept_version: u64,
    /// Rows read: the first ones of the result, or of the rows kept by the
    /// filter of the grid.
    read: usize,
    /// Rows the filters on cells left among them.
    selected: usize,
    /// Finest groups of these rows.
    finest: groups::Finest,
    /// States of the finest groups of each measure, all of them adding up;
    /// none for a table that reads all its rows each time.
    partials: Vec<Partial>,
}

/// Levels of a column at the precisions asked, each built the first time: a
/// list, as the free slices have no end, in the order of the demands. A result
/// is read at few precisions.
#[derive(Default)]
struct DerivedLevels(OnceCell<Box<(DerivedLevel, DerivedLevels)>>);

impl DerivedLevels {
    /// Level at a precision, which `build` builds when it is asked first.
    fn at(&self, precision: Precision, build: impl FnOnce() -> DerivedLevel) -> &DerivedLevel {
        let mut levels = self;
        while let Some(held) = levels.0.get() {
            if held.0.precision == precision {
                return &held.0;
            }
            levels = &held.1;
        }
        let added = levels
            .0
            .get_or_init(|| Box::new((build(), DerivedLevels::default())));
        &added.0
    }

    /// Changes each level built.
    fn for_each(&mut self, mut change: impl FnMut(&mut DerivedLevel)) {
        let mut levels = self;
        while let Some(held) = levels.0.get_mut() {
            change(&mut held.0);
            levels = &mut held.1;
        }
    }
}

/// Engine of one result: its rows, and the forms derived from its columns,
/// built once, the first time a table needs them, then extended to the rows
/// that arrive.
pub struct Engine {
    /// Rows of the result.
    store: Store,
    /// Rows taken into account: the first ones of the store, until `grow`
    /// takes in those appended since.
    rows: usize,
    /// Family of each column.
    families: Vec<Family>,
    /// Dictionary of each column, with the index of its texts.
    dictionaries: Vec<OnceCell<Encoder>>,
    /// Numbers of each column of numbers, or the cell it cannot read.
    numbers: Vec<OnceCell<Result<Numbers, NumberError>>>,
    /// Values of each column in the binary order of their texts, NULL first.
    text_ranks: Vec<OnceCell<Ranking<Bounds>>>,
    /// Rank of each value of each column, by code, in the order of the grid,
    /// when the page gave them.
    page_ranks: Vec<Option<Vec<u32>>>,
    /// Values of each column of numbers by value, as `MIN` and `MAX` compare
    /// them.
    value_ranks: Vec<OnceCell<Ranking<u32>>>,
    /// Levels of each column at the precisions asked.
    derived: Vec<DerivedLevels>,
    /// Longest text of the cells of each column, in characters.
    longest: Vec<OnceCell<usize>>,
    /// Rows kept by the filter of the grid, in their order; `None` for all.
    kept: Option<Vec<u32>>,
    /// Version of the rows kept, which changes when the filter of the grid
    /// changes, and stays when it extends to the rows taken in.
    kept_version: u64,
    /// State of the last table `update` computed.
    accumulation: Option<Accumulation>,
    /// Has the result received its last row (`seal`)?
    sealed: bool,
}

impl Engine {
    /// Creates the engine of a result, with the family of each column.
    ///
    /// # Panics
    ///
    /// If the store does not have one column per family.
    pub fn new(store: Store, families: Vec<Family>) -> Self {
        assert_eq!(
            store.column_count(),
            families.len(),
            "one family per column"
        );
        let columns = families.len();
        Engine {
            rows: store.row_count(),
            store,
            families,
            dictionaries: (0..columns).map(|_| OnceCell::new()).collect(),
            numbers: (0..columns).map(|_| OnceCell::new()).collect(),
            text_ranks: (0..columns).map(|_| OnceCell::new()).collect(),
            page_ranks: vec![None; columns],
            value_ranks: (0..columns).map(|_| OnceCell::new()).collect(),
            derived: (0..columns).map(|_| DerivedLevels::default()).collect(),
            longest: (0..columns).map(|_| OnceCell::new()).collect(),
            kept: None,
            kept_version: 0,
            accumulation: None,
            sealed: false,
        }
    }

    /// Rows of the result.
    pub fn store(&self) -> &Store {
        &self.store
    }

    /// Rows of the result, to append the rows received since: they count once
    /// `grow` has taken them in.
    pub fn store_mut(&mut self) -> &mut Store {
        &mut self.store
    }

    /// Number of rows taken into account.
    pub fn rows(&self) -> usize {
        self.rows
    }

    /// Takes in the rows appended to the store since the engine was created or
    /// last grew: those that every column holds. The forms already built from
    /// the columns read only these rows. A column whose dictionary gains values
    /// ranks them among the others; the ranks the page gave it are dropped, as
    /// they do not rank the new values.
    ///
    /// # Returns
    ///
    /// The columns whose ranks given by the page were dropped: the page gives
    /// them again (`set_ranks`), or they follow the binary order of the texts.
    ///
    /// # Panics
    ///
    /// If the engine is sealed and rows were appended since.
    pub fn grow(&mut self) -> Vec<usize> {
        let (start, end) = (self.rows, self.store.row_count());
        let mut dropped = Vec::new();
        if end <= start {
            return dropped;
        }
        assert!(!self.sealed, "rows appended after the last one");
        self.rows = end;
        for column in 0..self.families.len() {
            let cells = self.store.column(column).expect("one column per family");
            let failed = match self.numbers[column].get_mut() {
                Some(Ok(numbers)) => numbers.extend(cells, end).err(),
                _ => None,
            };
            if let Some(error) = failed {
                self.numbers[column] = OnceCell::from(Err(error));
                self.value_ranks[column].take();
            }
            if let Some(encoder) = self.dictionaries[column].get_mut() {
                let values = encoder.dictionary().len();
                encoder.extend(cells, end);
                let dictionary = encoder.dictionary();
                if dictionary.len() > values && self.page_ranks[column].take().is_some() {
                    dropped.push(column);
                }
                if let Some(ranking) = self.text_ranks[column].get_mut() {
                    rank_texts(ranking, dictionary, cells);
                }
                let numbers = self.numbers[column]
                    .get()
                    .and_then(|numbers| numbers.as_ref().ok());
                if let (Some(ranking), Some(numbers)) =
                    (self.value_ranks[column].get_mut(), numbers)
                {
                    rank_numbers(ranking, dictionary, numbers);
                }
                self.derived[column].for_each(|level| level.extend(cells, dictionary));
            }
            if let Some(longest) = self.longest[column].get_mut() {
                let lengths = cells.cells_in(start..end).flatten();
                *longest = lengths
                    .map(|text| text.chars().count())
                    .fold(*longest, usize::max);
            }
        }
        dropped
    }

    /// Takes in the last rows of the result (`grow`), then drops what only
    /// the rows to come need: the indexes of the dictionaries, the order of
    /// the ranked values, the state of the last table, and the room the
    /// arrays reserved. The forms built later from the columns hold no more
    /// than these. A table is then computed from all the rows.
    ///
    /// # Returns
    ///
    /// The columns whose ranks given by the page were dropped (`grow`).
    pub fn seal(&mut self) -> Vec<usize> {
        let dropped = self.grow();
        self.sealed = true;
        self.accumulation = None;
        self.store.shrink_to_fit();
        for column in 0..self.families.len() {
            if let Some(encoder) = self.dictionaries[column].get_mut() {
                encoder.seal();
            }
            if let Some(Ok(numbers)) = self.numbers[column].get_mut() {
                match numbers {
                    Numbers::Exact(numbers) => numbers.values.shrink_to_fit(),
                    Numbers::Float(numbers) => numbers.values.shrink_to_fit(),
                }
            }
            if let Some(ranking) = self.text_ranks[column].get_mut() {
                ranking.seal();
            }
            if let Some(ranking) = self.value_ranks[column].get_mut() {
                ranking.seal();
            }
            self.derived[column].for_each(DerivedLevel::seal);
        }
        dropped
    }

    /// Dictionary of column `column`.
    fn dictionary(&self, column: usize) -> Result<&Dictionary, Error> {
        let cells = self
            .store
            .column(column)
            .ok_or(Error::UnknownColumn(column))?;
        let encoder = self.dictionaries[column].get_or_init(|| {
            let mut encoder = Encoder::default();
            encoder.extend(cells, self.rows);
            if self.sealed {
                encoder.seal();
            }
            encoder
        });
        Ok(encoder.dictionary())
    }

    /// Distinct values of column `column`, by code: their text, `None` for
    /// NULL. The page ranks them in the order of the grid (`set_ranks`).
    pub fn distinct(&self, column: usize) -> Result<Vec<Option<&str>>, Error> {
        let dictionary = self.dictionary(column)?;
        let cells = &self.store.column(column).expect("column of the dictionary");
        Ok((0..dictionary.len() as u32)
            .map(|code| dictionary.value(cells, code))
            .collect())
    }

    /// Distinct values of a level, which the list of a filter offers: those of
    /// `distinct`, or the labels of its periods in the order of time, NULL first,
    /// without the cells outside of the calendar.
    pub fn distinct_at(&self, level: Level) -> Result<Vec<Option<&str>>, Error> {
        match self.settle(level)?.precision {
            Some(precision) => Ok(self.derived(level.column, precision)?.listed()),
            None => self.distinct(level.column),
        }
    }

    /// Sets the rank of each distinct value of column `column`, by code, in
    /// the order of `distinct`.
    pub fn set_ranks(&mut self, column: usize, ranks: Vec<u32>) -> Result<(), Error> {
        let values = self.dictionary(column)?.len();
        let mut seen = vec![false; values];
        for &rank in &ranks {
            match seen.get_mut(rank as usize) {
                Some(slot) if !*slot => *slot = true,
                _ => return Err(Error::Ranks(column)),
            }
        }
        if ranks.len() != values {
            return Err(Error::Ranks(column));
        }
        self.page_ranks[column] = Some(ranks);
        Ok(())
    }

    /// Ranks of the values of column `column`: those given by the page, or the
    /// binary order of the texts, NULL first.
    fn ranks(&self, column: usize) -> Result<&[u32], Error> {
        match &self.page_ranks[column] {
            Some(ranks) => Ok(ranks),
            None => self.text_ranks(column),
        }
    }

    /// Ranks of the values of column `column` in the binary order of their
    /// texts, NULL first.
    fn text_ranks(&self, column: usize) -> Result<&[u32], Error> {
        let dictionary = self.dictionary(column)?;
        let cells = self.store.column(column).expect("column of the dictionary");
        let ranking = self.text_ranks[column].get_or_init(|| {
            let mut ranking = Ranking::default();
            rank_texts(&mut ranking, dictionary, cells);
            if self.sealed {
                ranking.seal();
            }
            ranking
        });
        Ok(&ranking.ranks)
    }

    /// Ranks of the values of column `column`, as `MIN` and `MAX` compare
    /// them: numbers by value, a `NaN` after the others, and any other value
    /// by code points, the order of the bytes of UTF-8, NULL first. The order
    /// of the page only ranks the groups.
    fn value_ranks(&self, measure: usize, column: usize) -> Result<&[u32], Error> {
        if !self.families[column].is_number() {
            return self.text_ranks(column);
        }
        let dictionary = self.dictionary(column)?;
        let numbers = self.numbers(measure, column)?;
        let ranking = self.value_ranks[column].get_or_init(|| {
            let mut ranking = Ranking::default();
            rank_numbers(&mut ranking, dictionary, numbers);
            if self.sealed {
                ranking.seal();
            }
            ranking
        });
        Ok(&ranking.ranks)
    }

    /// A level whose classes are settled: a number of classes becomes a width,
    /// read in the numbers of the rows kept, whatever the filters of the table.
    /// Any other level stays as it is.
    fn settle(&self, level: Level) -> Result<Level, Error> {
        let Some(Precision::Classes(classes)) = level.precision else {
            return Ok(level);
        };
        let column = level.column;
        let family = self.families.get(column);
        let family = family.ok_or(Error::UnknownColumn(column))?;
        if !family.is_number() {
            return Err(Error::ClassesNotNumeric { column });
        }
        let extent = if classes.reads_extent() {
            self.extent(column)?
        } else {
            None
        };
        let settled = classes.settle(extent);
        let settled = settled.filter(|classes| classes.classing().is_some());
        let settled = settled.ok_or(Error::Classes { column })?;
        Ok(Level {
            column,
            precision: Some(Precision::Classes(settled)),
        })
    }

    /// Lowest and highest numbers of column `column` among the rows kept, `None`
    /// without any.
    fn extent(&self, column: usize) -> Result<Option<Extent>, Error> {
        let valid = self.validity(column)?;
        let kept: Box<dyn Iterator<Item = usize>> = match &self.kept {
            Some(rows) => Box::new(rows.iter().map(|&row| row as usize)),
            None => Box::new(0..self.rows),
        };
        let rows = kept.filter(|&row| valid[row]);
        // The measure only names the error of a column without numbers.
        Ok(match self.numbers(0, column)? {
            Numbers::Exact(numbers) => {
                let unit = 10i128.pow(numbers.scale);
                let start = (i128::MAX, i128::MIN, true);
                let (lowest, highest, whole) = rows.fold(start, |(low, high, whole), row| {
                    let number = numbers.values.get(row);
                    (
                        low.min(number),
                        high.max(number),
                        whole && number % unit == 0,
                    )
                });
                (lowest <= highest).then(|| Extent {
                    lowest: Decimal::new(lowest, numbers.scale),
                    highest: Decimal::new(highest, numbers.scale),
                    whole,
                })
            }
            Numbers::Float(numbers) => {
                let start = (f64::INFINITY, f64::NEG_INFINITY, true);
                let (lowest, highest, whole) = rows
                    .map(|row| numbers.values[row])
                    .filter(|number| number.is_finite())
                    .fold(start, |(low, high, whole), number| {
                        (
                            low.min(number),
                            high.max(number),
                            whole && number.fract() == 0.0,
                        )
                    });
                let read = |number: f64| {
                    Decimal::parse(&number.to_string()).ok_or(Error::Classes { column })
                };
                if lowest <= highest {
                    Some(Extent {
                        lowest: read(lowest)?,
                        highest: read(highest)?,
                        whole,
                    })
                } else {
                    None
                }
            }
        })
    }

    /// A request whose classes are settled, `None` when it holds none.
    fn settled(&self, request: &Request) -> Result<Option<Request>, Error> {
        let classes = |level: &Level| matches!(level.precision, Some(Precision::Classes(_)));
        let mut request = request.clone();
        let mut found = false;
        for level in request.levels_mut() {
            if classes(level) {
                found = true;
                *level = self.settle(*level)?;
            }
        }
        Ok(found.then_some(request))
    }

    /// Level of column `column` at a precision.
    fn derived(&self, column: usize, precision: Precision) -> Result<&DerivedLevel, Error> {
        let dictionary = self.dictionary(column)?;
        let cells = self.store.column(column).expect("column of the dictionary");
        Ok(self.derived[column].at(precision, || {
            let mut level = DerivedLevel::of(cells, dictionary, precision);
            if self.sealed {
                level.seal();
            }
            level
        }))
    }

    /// Code of each row of a level: one per value of its column, or one per
    /// period of its dates.
    fn level_dictionary(&self, level: Level) -> Result<&Dictionary, Error> {
        match level.precision {
            Some(precision) => Ok(&self.derived(level.column, precision)?.dictionary),
            None => self.dictionary(level.column),
        }
    }

    /// Rank of each code of a level as `MIN` and `MAX` of measure `measure`
    /// compare them: its values (`value_ranks`), or its periods in the order of
    /// time.
    fn extreme_ranks(&self, measure: usize, level: Level) -> Result<&[u32], Error> {
        match level.precision {
            Some(precision) => Ok(&self.derived(level.column, precision)?.ranks),
            None => self.value_ranks(measure, level.column),
        }
    }

    /// Stops on the first selected row whose cell a precision of these levels
    /// cannot read.
    fn check_dates(&self, levels: &[Level], selection: &[u32]) -> Result<(), Error> {
        for &Level { column, precision } in levels {
            if let Some(precision) = precision
                && let Some(row) = self.derived(column, precision)?.first_outside(selection)
            {
                return Err(match precision {
                    Precision::Classes(_) => Error::Number {
                        column,
                        error: NumberError::Invalid { row: row as usize },
                    },
                    _ => Error::InvalidDate { column, row },
                });
            }
        }
        Ok(())
    }

    /// Code of each row and rank of each code of some levels.
    fn levels(&self, levels: &[Level]) -> Result<(Vec<&Dictionary>, Vec<&[u32]>), Error> {
        let mut dictionaries = Vec::with_capacity(levels.len());
        let mut ranks = Vec::with_capacity(levels.len());
        for &Level { column, precision } in levels {
            match precision {
                Some(precision) => {
                    let derived = self.derived(column, precision)?;
                    dictionaries.push(&derived.dictionary);
                    ranks.push(derived.ranks.as_slice());
                }
                None => {
                    dictionaries.push(self.dictionary(column)?);
                    ranks.push(self.ranks(column)?);
                }
            }
        }
        Ok((dictionaries, ranks))
    }

    /// Value of a level at the first row of one of its nodes: the cell of its
    /// column, or the label of its period, `None` for NULL.
    pub(crate) fn level_value(&self, level: Level, row: u32) -> Option<&str> {
        match level.precision {
            Some(precision) => self
                .derived(level.column, precision)
                .ok()
                .and_then(|derived| derived.label(row)),
            None => self
                .store
                .column(level.column)
                .and_then(|cells| cells.get(row as usize)),
        }
    }

    /// Longest text of the values of a level, in characters: of the cells of
    /// its column, or of the labels of its periods. No `MIN` or `MAX` of the
    /// level is longer; `usize::MAX` for a level that cannot be read.
    pub(crate) fn longest_text(&self, level: Level) -> usize {
        match level.precision {
            Some(precision) => self
                .derived(level.column, precision)
                .map_or(usize::MAX, |derived| derived.longest),
            None => *self.longest[level.column].get_or_init(|| {
                self.store.column(level.column).map_or(usize::MAX, |cells| {
                    cells
                        .cells_in(0..self.rows)
                        .flatten()
                        .map(|text| text.chars().count())
                        .max()
                        .unwrap_or(0)
                })
            }),
        }
    }

    /// Keeps only some rows, those the filter of the grid keeps; `None` keeps
    /// them all.
    pub fn set_kept(&mut self, rows: Option<Vec<u32>>) -> Result<(), Error> {
        if let Some(&row) = rows
            .iter()
            .flatten()
            .find(|&&row| row as usize >= self.rows)
        {
            return Err(Error::UnknownRow(row));
        }
        self.kept = rows;
        self.kept_version += 1;
        Ok(())
    }

    /// Adds rows to those the filter of the grid keeps, after them: those it
    /// keeps among the rows taken in since. Without a filter, every row is
    /// kept already.
    pub fn extend_kept(&mut self, rows: &[u32]) -> Result<(), Error> {
        if let Some(&row) = rows.iter().find(|&&row| row as usize >= self.rows) {
            return Err(Error::UnknownRow(row));
        }
        if let Some(kept) = &mut self.kept {
            kept.extend_from_slice(rows);
        }
        Ok(())
    }

    /// Numbers of column `column`, read by its family.
    fn numbers(&self, measure: usize, column: usize) -> Result<&Numbers, Error> {
        let cells = self
            .store
            .column(column)
            .ok_or(Error::UnknownColumn(column))?;
        let family = self.families[column];
        if !family.is_number() {
            return Err(Error::NotNumeric { measure });
        }
        self.numbers[column]
            .get_or_init(|| {
                let mut numbers = match family {
                    Family::Exact => Numbers::Exact(Exact::default()),
                    _ => Numbers::Float(Approx::default()),
                };
                numbers.extend(cells, self.rows).map(|()| numbers)
            })
            .as_ref()
            .map_err(|error| Error::Number {
                column,
                error: error.clone(),
            })
    }

    /// Validity of the cells of column `column`.
    fn validity(&self, column: usize) -> Result<&[bool], Error> {
        self.store
            .column(column)
            .map(|cells| cells.validity())
            .ok_or(Error::UnknownColumn(column))
    }

    /// Numbers of column `column`, as `SUM` and `AVG` add them up.
    fn addends(&self, index: usize, column: usize) -> Result<Input<'_>, Error> {
        Ok(match self.numbers(index, column)? {
            Numbers::Exact(numbers) => Input::Exact(numbers, self.validity(column)?),
            Numbers::Float(numbers) => Input::Float(numbers, self.validity(column)?),
        })
    }

    /// Numbers of column `column`, each added once per group.
    fn distinct_addends(&self, index: usize, column: usize) -> Result<Input<'_>, Error> {
        let numbers = self.numbers(index, column)?;
        let valid = self.validity(column)?;
        let dictionary = self.dictionary(column)?;
        Ok(match numbers {
            Numbers::Exact(numbers) => Input::DistinctExact(numbers, valid, dictionary),
            Numbers::Float(numbers) => Input::DistinctFloat(numbers, valid, dictionary),
        })
    }

    /// Values of a level, as `MIN` or, with `largest`, `MAX` compares them.
    fn extreme(&self, index: usize, level: Level, largest: bool) -> Result<Input<'_>, Error> {
        Ok(Input::Extreme(Extreme {
            level,
            dictionary: self.level_dictionary(level)?,
            ranks: self.extreme_ranks(index, level)?,
            valid: self.validity(level.column)?,
            largest,
        }))
    }

    /// Values a `GROUP_CONCAT` joins, with the keys of their order.
    fn joined<'a>(&'a self, index: usize, concat: &'a Concat) -> Result<Input<'a>, Error> {
        let keys = concat
            .order
            .iter()
            .map(|key| {
                Ok(OrderKey {
                    codes: &self.dictionary(key.column)?.codes,
                    ranks: self.value_ranks(index, key.column)?,
                    valid: self.validity(key.column)?,
                    descending: key.descending,
                })
            })
            .collect::<Result<Vec<_>, Error>>()?;
        Ok(Input::Joined(Joined {
            engine: self,
            concat,
            codes: &self.level_dictionary(concat.level)?.codes,
            valid: self.validity(concat.level.column)?,
            keys,
        }))
    }

    /// Values measure `measure` reads.
    fn input<'a>(&'a self, index: usize, measure: &'a Measure) -> Result<Input<'a>, Error> {
        Ok(match *measure {
            Measure::CountStar => Input::Rows,
            Measure::Count(column) => Input::Cells(self.validity(column)?),
            Measure::CountDistinct(level) => Input::Distinct(
                &self.level_dictionary(level)?.codes,
                self.validity(level.column)?,
            ),
            Measure::Sum(column) => self.addends(index, column)?,
            Measure::SumDistinct(column) => self.distinct_addends(index, column)?,
            Measure::Avg(column) => Input::Average(Box::new(self.addends(index, column)?)),
            Measure::AvgDistinct(column) => {
                Input::Average(Box::new(self.distinct_addends(index, column)?))
            }
            Measure::Min(level) => self.extreme(index, level, false)?,
            Measure::Max(level) => self.extreme(index, level, true)?,
            Measure::GroupConcat(ref concat) => self.joined(index, concat)?,
        })
    }

    /// What a sort compares of a value of measure `measure`: a value of a
    /// level by its rank, as `MIN` and `MAX` compare it, a text by code points.
    pub(crate) fn sort_key<'v>(
        &self,
        measure: usize,
        value: Value<'v>,
    ) -> Result<SortKey<'v>, Error> {
        Ok(match value {
            Value::Empty | Value::Null => SortKey::Missing,
            Value::Count(count) => SortKey::Exact(i128::from(count)),
            Value::Exact(number, _) | Value::Share(number, _) => SortKey::Exact(number),
            Value::Float(number) => SortKey::Float(number),
            Value::Cell(level, row) => {
                let code = self.level_dictionary(level)?.codes.get(row as usize);
                let ranks = self.extreme_ranks(measure, level)?;
                SortKey::Exact(i128::from(ranks[code as usize]))
            }
            Value::Text(text) => SortKey::Text(text),
        })
    }

    /// Computes a table over the rows kept and its filters leave, in the order
    /// of the labels. As in SQL, the rows that a filter on cells leaves out stop
    /// nothing, and those of a group a filter on a measure drops have been read:
    /// a date outside of the calendar in one of them stops a precision of a
    /// level or of a measure.
    pub fn compute(&self, request: &Request) -> Result<Table, Error> {
        self.accumulate(request, None, false)
            .map(|(table, _)| table)
    }

    /// Computes a table as `compute` does, and keeps its finest groups and the
    /// states of its measures: the next update of the same request adds only
    /// the rows taken in since, and those the filter of the grid keeps among
    /// them (`extend_kept`). The table is the one `compute` gives.
    ///
    /// A new request, a new filter of the grid (`set_kept`), or exact numbers
    /// of a finer scale among the new rows start from all the rows again; so
    /// does each update of a table whose measures do not add up (distinct
    /// values, `GROUP_CONCAT`) or that filters on a measure: they read all its
    /// rows. A refused update keeps no state, nor does a sealed engine
    /// (`seal`): no row is to come.
    pub fn update(&mut self, request: &Request) -> Result<Table, Error> {
        let previous = self.accumulation.take();
        let (table, accumulation) = self.accumulate(request, previous, !self.sealed)?;
        self.accumulation = accumulation;
        Ok(table)
    }

    /// Adds the rows to read to the state of a table, the previous one when
    /// it holds, and computes the table.
    ///
    /// # Returns
    ///
    /// The table, and, if `keep` and its measures all add up, its state.
    fn accumulate(
        &self,
        request: &Request,
        previous: Option<Accumulation>,
        keep: bool,
    ) -> Result<(Table, Option<Accumulation>), Error> {
        let settled = self.settled(request)?;
        let request = settled.as_ref().unwrap_or(request);
        let (row_levels, row_ranks) = self.levels(&request.rows)?;
        let (column_levels, column_ranks) = self.levels(&request.columns)?;
        let inputs = request
            .measures
            .iter()
            .enumerate()
            .map(|(index, measure)| self.input(index, measure))
            .collect::<Result<Vec<_>, _>>()?;
        let filters_measures = request
            .filters
            .iter()
            .any(|filter| matches!(filter, Filter::Measure { .. }));
        let partials: Option<Vec<Partial>> = if filters_measures {
            None
        } else {
            inputs.iter().map(Partial::of).collect()
        };
        let levels: Vec<&Dictionary> = row_levels.iter().chain(&column_levels).copied().collect();
        let mut accumulation = previous
            .filter(|previous| {
                partials.as_ref().is_some_and(|partials| {
                    previous.request == *request
                        && previous.kept_version == self.kept_version
                        && previous
                            .partials
                            .iter()
                            .map(Partial::scale)
                            .eq(partials.iter().map(Partial::scale))
                })
            })
            .unwrap_or_else(|| Accumulation {
                request: request.clone(),
                kept_version: self.kept_version,
                read: 0,
                selected: 0,
                finest: groups::Finest::new(levels.len()),
                partials: partials.clone().unwrap_or_default(),
            });

        let all: Vec<u32>;
        let (to_read, read) = match &self.kept {
            Some(rows) => (&rows[accumulation.read..], rows.len()),
            None => {
                all = (accumulation.read as u32..self.rows as u32).collect();
                (all.as_slice(), self.rows)
            }
        };
        let selection = self.keep_by_cells(&request.filters, to_read)?;
        self.check_dates(&request.rows, &selection)?;
        self.check_dates(&request.columns, &selection)?;
        let measure_levels: Vec<Level> =
            request.measures.iter().filter_map(|m| m.level()).collect();
        self.check_dates(&measure_levels, &selection)?;
        let selection = self.keep_by_measures(&request.filters, selection)?;
        let selection = selection.as_ref();

        let finest = accumulation.finest.add(&levels, selection);
        let finest_groups = accumulation.finest.len();
        for (measure, (partial, input)) in accumulation.partials.iter_mut().zip(&inputs).enumerate()
        {
            partial
                .add(input, selection, &finest, finest_groups)
                .map_err(|_| Error::Overflow { measure })?;
        }
        accumulation.read = read;
        accumulation.selected += selection.len();
        let keep = keep && partials.is_some();
        let partials = if keep {
            accumulation.partials.clone()
        } else {
            std::mem::take(&mut accumulation.partials)
        };

        let first_rows = &accumulation.finest.first_rows;
        let (mut rows, row_leaves) = groups::tree(&row_levels, first_rows);
        let (mut columns, column_leaves) = groups::tree(&column_levels, first_rows);
        let groups = groups::Groups::new(&rows, &columns, &row_leaves, &column_leaves);
        let mut partials = partials.into_iter();
        let states = inputs
            .iter()
            .enumerate()
            .map(|(measure, input)| {
                let state = match partials.next() {
                    Some(partial) => partial.state(input, groups.len(), &groups.merges),
                    None => measures::accumulate(
                        input,
                        selection,
                        &finest,
                        groups.len(),
                        &groups.merges,
                    ),
                }
                .map_err(|_| Error::Overflow { measure })?;
                match request.show_as.get(measure).copied().unwrap_or_default() {
                    ShowAs::Value => Ok(state),
                    ShowAs::RowShare { decimals } => {
                        shares(&state, &groups, measure, decimals, |row, _| (row, 0))
                    }
                    ShowAs::ColumnShare { decimals } => {
                        shares(&state, &groups, measure, decimals, |_, column| (0, column))
                    }
                }
            })
            .collect::<Result<Vec<_>, _>>()?;
        let nothing = request
            .measures
            .iter()
            .zip(&states)
            .enumerate()
            .map(|(index, (measure, state))| {
                let show_as = request.show_as.get(index).copied().unwrap_or_default();
                absent::nothing(measure, show_as, state)
            })
            .collect();
        // The nodes without a row come after the groups, which hold none of them.
        let absent_rows = AbsentNodes::add(self, &request.rows, &request.fill_rows, &mut rows)?;
        let absent_columns =
            AbsentNodes::add(self, &request.columns, &request.fill_columns, &mut columns)?;
        let parts = table::Parts {
            groups,
            rows,
            columns,
            absent_rows,
            absent_columns,
            nothing,
            row_levels: request.rows.clone(),
            column_levels: request.columns.clone(),
            states,
            finest_groups,
            selected_rows: accumulation.selected,
        };
        let table = Table::new(parts, &row_ranks, &column_ranks);
        Ok((table, keep.then_some(accumulation)))
    }
}

#[cfg(test)]
mod absent_tests;
#[cfg(test)]
mod classes_tests;
#[cfg(test)]
mod streaming_tests;
#[cfg(test)]
mod tests;
