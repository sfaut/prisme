//! WebAssembly side of the Pivoteur: the engine of `prisme-pivot`, compiled
//! to `wasm32-unknown-unknown` and run in a Worker of the page
//! (`web/src/components/pivot/pivotWorker.ts`), on one thread.
//!
//! The rows stay in the page, where the grid holds them: the Worker copies
//! them into the memory of the module as they arrive, block by block and
//! column by column (UTF-8 bytes, offset and validity of each cell, as in
//! `bench/pivot/js/transfer.mjs`), and asks for tables, for the windows of a
//! table the page shows, and for the positions of the columns it names by
//! their values. A table never leaves the module whole.
//!
//! The engine of the result starts with its columns (`begin`), and takes in
//! the rows copied since on demand (`grow`): a table asked during the
//! reception is computed on the rows taken in, and the next one adds only the
//! rows taken in since to its state (`Engine::update`). The end of the
//! reception (`finish`) seals the engine: no row comes after.
//!
//! The functions are exported without `wasm-bindgen`: they take and return
//! numbers, and addresses in the memory of the module. Those that answer
//! with data write JSON (`json.rs`) and return its length in bytes;
//! `output_address` gives its address. A refused call answers
//! `{"error": {"kind", …}}`.

mod json;

use std::alloc::{Layout as MemoryLayout, alloc, dealloc, handle_alloc_error};
use std::cell::RefCell;
use std::slice;

use prisme_pivot::{
    AxisOrder, Classes, Comparison, Concat, ConcatKey, Decimal, EmptyValue, Engine, Family,
    Filling, Filter, Form, Instant, Layout, Level, MAX_SHARE_DECIMALS, Measure, Order, Part,
    Precision, Request, ShowAs, Slice, Table, Test, Totals, Unit, ValueOrder,
};
use prisme_store::{Store, parse_exact};

/// Alignment of the memory reserved for JavaScript, enough for the offsets
/// and the row numbers (`u32`).
const ALIGN: usize = 8;

/// Word that stands for NULL in a path of values (see `order`).
const NULL_STEP: u32 = u32::MAX;

/// Kind of the measure `GROUP_CONCAT(col)`, whose settings follow its level (see
/// `concat`).
const GROUP_CONCAT: u32 = 9;

/// Word that stands for a `GROUP_CONCAT` without `LIMIT` (see `concat`).
const NO_LIMIT: u32 = u32::MAX;

/// State of the module between two calls.
#[derive(Default)]
struct State {
    /// Engine of the result, from `begin`.
    engine: Option<Engine>,
    /// Has the result been copied whole (`finish`)? No block comes after.
    finished: bool,
    /// Last table computed.
    table: Option<Table>,
    /// Last answer written, as JSON.
    output: String,
}

thread_local! {
    /// State of the module, on its only thread.
    static STATE: RefCell<State> = RefCell::default();
}

/// Layout of `size` bytes of memory reserved for JavaScript.
fn layout(size: usize) -> MemoryLayout {
    MemoryLayout::from_size_align(size.max(1), ALIGN).expect("size below the memory of the module")
}

/// Reserves `size` bytes of memory for JavaScript, and returns their address.
#[unsafe(no_mangle)]
pub extern "C" fn reserve(size: usize) -> *mut u8 {
    let layout = layout(size);
    // SAFETY: the layout has a size above zero.
    let pointer = unsafe { alloc(layout) };
    if pointer.is_null() {
        handle_alloc_error(layout);
    }
    pointer
}

/// Frees memory reserved for JavaScript.
///
/// # Safety
///
/// `pointer` comes from `reserve(size)`, and is freed only once.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn release(pointer: *mut u8, size: usize) {
    // SAFETY: given by the caller.
    unsafe { dealloc(pointer, layout(size)) }
}

/// Address of the last answer written.
#[unsafe(no_mangle)]
pub extern "C" fn output_address() -> *const u8 {
    STATE.with_borrow(|state| state.output.as_ptr())
}

/// Writes an answer and returns its length in bytes.
fn answer(state: &mut State, write: impl FnOnce(&mut String, &State)) -> usize {
    let mut output = std::mem::take(&mut state.output);
    output.clear();
    write(&mut output, state);
    state.output = output;
    state.output.len()
}

/// Family of a column from its code: 1 exact numbers, 2 floats, 3 dates,
/// 4 instants, 5 hours, any other code for the other families.
fn family(code: u8) -> Family {
    match code {
        1 => Family::Exact,
        2 => Family::Float,
        3 => Family::Date,
        4 => Family::Datetime,
        5 => Family::Time,
        _ => Family::Other,
    }
}

/// Starts the copy of a result of `columns` columns, the family of each
/// given by a byte at `families` (see `family`), with the engine of its rows.
/// The previous result and its table are dropped.
///
/// # Safety
///
/// `families` holds `columns` bytes, untouched during the call.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn begin(families: *const u8, columns: usize) {
    // SAFETY: given by the caller.
    let families = unsafe { slice::from_raw_parts(families, columns) };
    STATE.with_borrow_mut(|state| {
        state.table = None;
        state.engine = None;
        let families = families.iter().map(|&code| family(code)).collect();
        state.engine = Some(Engine::new(Store::new(columns), families));
        state.finished = false;
    });
}

/// Appends a block of `rows` cells to column `column` of the copy under way:
/// `length` bytes of UTF-8 text at `bytes`, `rows + 1` offsets at `offsets`
/// (cell `row` runs from `offsets[row]` to `offsets[row + 1]`), one validity
/// byte per row at `valid` (0 for NULL). The rows count once every column
/// holds them and the engine has taken them in (`grow`). Returns 0, or the
/// length of the error written.
///
/// # Safety
///
/// The three addresses hold what is described above, untouched during the
/// call.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn append(
    column: usize,
    bytes: *const u8,
    length: usize,
    offsets: *const u32,
    valid: *const u8,
    rows: usize,
) -> usize {
    // SAFETY: given by the caller.
    let (bytes, offsets, valid) = unsafe {
        (
            slice::from_raw_parts(bytes, length),
            slice::from_raw_parts(offsets, rows + 1),
            slice::from_raw_parts(valid, rows),
        )
    };
    STATE.with_borrow_mut(|state| {
        let target = state
            .engine
            .as_mut()
            .filter(|_| !state.finished)
            .and_then(|engine| engine.store_mut().column_mut(column));
        match target.map(|target| target.append(bytes, offsets, valid)) {
            Some(Ok(())) => 0,
            Some(Err(error)) => answer(state, |json, _| {
                json::state_error(json, "block", Some(&error))
            }),
            None => answer(state, |json, _| {
                json::state_error(json, "not_loading", None)
            }),
        }
    })
}

/// Takes in the rows copied since the last call (`Engine::grow`). Writes
/// `{"rows", "dropped"}`: the rows taken into account, and the columns whose
/// ranks given by the page were dropped, as they do not rank the new values
/// (`set_ranks`); or an error.
#[unsafe(no_mangle)]
pub extern "C" fn grow() -> usize {
    STATE.with_borrow_mut(|state| {
        let grown = state
            .engine
            .as_mut()
            .map(|engine| (engine.grow(), engine.rows()));
        answer(state, |json, _| match grown {
            Some((dropped, rows)) => json::grown(json, rows, &dropped),
            None => json::state_error(json, "no_result", None),
        })
    })
}

/// Ends the copy under way: the engine takes in its last rows, then is
/// sealed, as no row comes after (`Engine::seal`). Returns 0, or the length
/// of the error written if no copy is under way or its columns do not have
/// the same number of rows.
#[unsafe(no_mangle)]
pub extern "C" fn finish() -> usize {
    STATE.with_borrow_mut(|state| match state.engine.as_mut() {
        Some(engine) if !state.finished => {
            let store = engine.store();
            let rows = store.row_count();
            let complete = (0..store.column_count()).all(|column| {
                store
                    .column(column)
                    .is_some_and(|cells| cells.len() == rows)
            });
            if complete {
                // The result is complete: its caches keep no room for more rows.
                engine.seal();
                state.finished = true;
                0
            } else {
                answer(state, |json, _| json::state_error(json, "incomplete", None))
            }
        }
        _ => answer(state, |json, _| {
            json::state_error(json, "not_loading", None)
        }),
    })
}

/// Writes the distinct values of a level of `length` words (`u32`) at `words`
/// (see `next_level`). As they are, by code: the page ranks them in the order of
/// the grid (`set_ranks`). At a precision, the labels of the periods in the order
/// of time.
///
/// # Safety
///
/// `words` holds `length` numbers, untouched during the call.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn distinct(words: *const u32, length: usize) -> usize {
    // SAFETY: given by the caller.
    let words = unsafe { slice::from_raw_parts(words, length) };
    let level = next_level(&mut words.iter().copied());
    STATE.with_borrow_mut(|state| {
        answer(state, |json, state| match (&state.engine, level) {
            (Some(engine), Some(level)) => match engine.distinct_at(level) {
                Ok(values) => json::distinct(json, &values),
                Err(error) => json::error(json, &error),
            },
            (None, _) => json::state_error(json, "no_result", None),
            (_, None) => json::state_error(json, "request", None),
        })
    })
}

/// Sets the rank of each distinct value of column `column`: `count` ranks
/// (`u32`) at `ranks`, by code. Writes `{}` or an error.
///
/// # Safety
///
/// `ranks` holds `count` numbers, untouched during the call.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn set_ranks(column: usize, ranks: *const u32, count: usize) -> usize {
    // SAFETY: given by the caller.
    let ranks = unsafe { slice::from_raw_parts(ranks, count) }.to_vec();
    STATE.with_borrow_mut(|state| {
        let result = state
            .engine
            .as_mut()
            .map(|engine| engine.set_ranks(column, ranks));
        answer(state, |json, _| match result {
            Some(Ok(())) => json.push_str("{}"),
            Some(Err(error)) => json::error(json, &error),
            None => json::state_error(json, "no_result", None),
        })
    })
}

/// Keeps only the rows the filter of the grid keeps, among those taken in:
/// `count` row numbers (`u32`) at `rows`, in their order; all the rows if
/// `all` is not 0. Writes `{}` or an error.
///
/// # Safety
///
/// Unless `all` is not 0, `rows` holds `count` numbers, untouched during the
/// call.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn set_kept(rows: *const u32, count: usize, all: u32) -> usize {
    let kept = if all != 0 {
        None
    } else {
        // SAFETY: given by the caller.
        Some(unsafe { slice::from_raw_parts(rows, count) }.to_vec())
    };
    STATE.with_borrow_mut(|state| {
        let result = state.engine.as_mut().map(|engine| engine.set_kept(kept));
        answer(state, |json, _| match result {
            Some(Ok(())) => json.push_str("{}"),
            Some(Err(error)) => json::error(json, &error),
            None => json::state_error(json, "no_result", None),
        })
    })
}

/// Adds rows to those the filter of the grid keeps, after them: `count` row
/// numbers (`u32`) at `rows`, among the rows taken in since the filter was
/// set (`Engine::extend_kept`). Writes `{}` or an error.
///
/// # Safety
///
/// `rows` holds `count` numbers, untouched during the call.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn extend_kept(rows: *const u32, count: usize) -> usize {
    // SAFETY: given by the caller.
    let rows = unsafe { slice::from_raw_parts(rows, count) };
    STATE.with_borrow_mut(|state| {
        let result = state.engine.as_mut().map(|engine| engine.extend_kept(rows));
        answer(state, |json, _| match result {
            Some(Ok(())) => json.push_str("{}"),
            Some(Err(error)) => json::error(json, &error),
            None => json::state_error(json, "no_result", None),
        })
    })
}

/// Word of a precision that is a free slice, whose settings follow it (see
/// `next_slice`).
const SLICE: u32 = 14;

/// Word of a precision that is classes of numbers, whose settings follow it (see
/// `next_classes`).
const CLASSES: u32 = 15;

/// Unit of a period, from its code: 1 year, 2 quarter, 3 month, 4 week, 5 date,
/// 6 hour, 7 minute, 8 second, 9 millisecond, 10 microsecond, 11 century,
/// 12 decade, 13 half of a year. `None` for another code.
fn unit(code: u32) -> Option<Unit> {
    Some(match code {
        1 => Unit::Year,
        2 => Unit::Quarter,
        3 => Unit::Month,
        4 => Unit::Week,
        5 => Unit::Date,
        6 => Unit::Hour,
        7 => Unit::Minute,
        8 => Unit::Second,
        9 => Unit::Millisecond,
        10 => Unit::Microsecond,
        11 => Unit::Century,
        12 => Unit::Decade,
        13 => Unit::Half,
        _ => return None,
    })
}

/// Part of a date, from its code: 21 quarter, 22 month, 23 week, 24 day of the
/// month, 25 day of the week, 26 hour, 27 minute, 28 second. `None` for another
/// code.
fn part(code: u32) -> Option<Part> {
    Some(match code {
        21 => Part::Quarter,
        22 => Part::Month,
        23 => Part::Week,
        24 => Part::Monthday,
        25 => Part::Weekday,
        26 => Part::Hour,
        27 => Part::Minute,
        28 => Part::Second,
        _ => return None,
    })
}

/// Reads an instant that can be left out: `NULL_STEP`, or its text (see
/// `path_step`). `None` for a text that is not an instant.
fn next_instant(words: &mut impl Iterator<Item = u32>) -> Option<Option<Instant>> {
    match path_step(words)? {
        Some(text) => Instant::parse(&text).map(Some),
        None => Some(None),
    }
}

/// Reads a free slice: its number of units, its unit (see `unit`), and its origin
/// (see `next_instant`).
fn next_slice(words: &mut impl Iterator<Item = u32>) -> Option<Slice> {
    Slice::new(words.next()?, unit(words.next()?)?, next_instant(words)?)
}

/// Reads a number that can be left out: `NULL_STEP`, or its text (see
/// `path_step`). `None` for a text that is not a number.
fn next_number(words: &mut impl Iterator<Item = u32>) -> Option<Option<Decimal>> {
    match path_step(words)? {
        Some(text) => Decimal::parse(&text).map(Some),
        None => Some(None),
    }
}

/// Reads classes of numbers: 0 and their width (see `next_number`), or 1 and
/// their number, then their lowest and highest values.
fn next_classes(words: &mut impl Iterator<Item = u32>) -> Option<Classes> {
    match words.next()? {
        0 => {
            let width = next_number(words)??;
            Classes::by_width(width, next_number(words)?, next_number(words)?)
        }
        1 => {
            let count = words.next()?;
            Classes::by_count(count, next_number(words)?, next_number(words)?)
        }
        _ => None,
    }
}

/// Reads a level: its column, then its precision, 0 for its values as they are,
/// the code of a period (see `unit`) or of a part of its dates (see `part`),
/// `SLICE` and a free slice (see `next_slice`), or `CLASSES` and classes of its
/// numbers (see `next_classes`).
fn next_level(words: &mut impl Iterator<Item = u32>) -> Option<Level> {
    let column = words.next()? as usize;
    let precision = match words.next()? {
        0 => None,
        SLICE => Some(Precision::Slice(next_slice(words)?)),
        CLASSES => Some(Precision::Classes(next_classes(words)?)),
        code => Some(
            unit(code)
                .map(Precision::Period)
                .or_else(|| part(code).map(Precision::Part))?,
        ),
    };
    Some(Level { column, precision })
}

/// Reads `count` levels (see `next_level`).
fn next_levels(words: &mut impl Iterator<Item = u32>, count: u32) -> Option<Vec<Level>> {
    (0..count).map(|_| next_level(words)).collect()
}

/// Reads the periods without a row a level shows: 0 for none; otherwise their
/// value, 1 that of the measure on no row, 2 NULL, 3 a number and its text (see
/// `path_step`), then the instants they start and end at beyond those of the data
/// (see `next_instant`).
fn next_filling(words: &mut impl Iterator<Item = u32>) -> Option<Option<Filling>> {
    let value = match words.next()? {
        0 => return Some(None),
        1 => EmptyValue::Measure,
        2 => EmptyValue::Null,
        3 => {
            let (number, scale) = parse_exact(&operand(words)?)?;
            EmptyValue::Number(number, scale)
        }
        _ => return None,
    };
    Some(Some(Filling {
        value,
        from: next_instant(words)?,
        to: next_instant(words)?,
    }))
}

/// Reads a measure: a kind (0 `COUNT(*)`, 1 `COUNT(col)`, 2 `SUM(col)`,
/// 3 `COUNT(DISTINCT col)`, 4 `SUM(DISTINCT col)`, 5 `AVG(col)`,
/// 6 `AVG(DISTINCT col)`, 7 `MIN(col)`, 8 `MAX(col)`), and a level (see
/// `next_level`), whose precision only kinds 3, 7 and 8 take; a `GROUP_CONCAT`,
/// kind 9, takes one too, then its settings (see `concat`). `None` for another
/// kind, or a precision it does not take.
fn next_measure(words: &mut impl Iterator<Item = u32>) -> Option<Measure> {
    let kind = words.next()?;
    let level = next_level(words)?;
    let column = level.column;
    if level.precision.is_some() && !matches!(kind, 3 | 7 | 8 | GROUP_CONCAT) {
        return None;
    }
    Some(match kind {
        0 => Measure::CountStar,
        1 => Measure::Count(column),
        2 => Measure::Sum(column),
        3 => Measure::CountDistinct(level),
        4 => Measure::SumDistinct(column),
        5 => Measure::Avg(column),
        6 => Measure::AvgDistinct(column),
        7 => Measure::Min(level),
        8 => Measure::Max(level),
        GROUP_CONCAT => Measure::GroupConcat(Box::new(concat(level, words)?)),
        _ => return None,
    })
}

/// Reads the settings of a `GROUP_CONCAT` of level `level`: a word not 0 for
/// `DISTINCT`, the number of keys of its order and each key (its column, a
/// word not 0 for descending), its separator (see `path_step`), which NULL
/// cannot be, its `OFFSET`, its `LIMIT` (`NO_LIMIT` without one), then its
/// longest text, in bytes.
fn concat(level: Level, words: &mut impl Iterator<Item = u32>) -> Option<Concat> {
    let distinct = words.next()? != 0;
    let keys = words.next()?;
    let order = (0..keys)
        .map(|_| {
            Some(ConcatKey {
                column: words.next()? as usize,
                descending: words.next()? != 0,
            })
        })
        .collect::<Option<Vec<_>>>()?;
    let separator = operand(words)?;
    let offset = u64::from(words.next()?);
    let limit = match words.next()? {
        NO_LIMIT => None,
        limit => Some(u64::from(limit)),
    };
    let max_bytes = words.next()? as usize;
    Some(Concat {
        level,
        distinct,
        order,
        separator,
        offset,
        limit,
        max_bytes,
    })
}

/// Reads a comparison: 0 `=`, 1 `<>`, 2 `<`, 3 `<=`, 4 `>`, 5 `>=`. `None` for
/// another code.
fn comparison(code: u32) -> Option<Comparison> {
    match code {
        0 => Some(Comparison::Equal),
        1 => Some(Comparison::NotEqual),
        2 => Some(Comparison::Less),
        3 => Some(Comparison::LessOrEqual),
        4 => Some(Comparison::Greater),
        5 => Some(Comparison::GreaterOrEqual),
        _ => None,
    }
}

/// Reads an operand (see `path_step`), which NULL cannot be.
fn operand(words: &mut impl Iterator<Item = u32>) -> Option<String> {
    path_step(words)?
}

/// Reads a test: a comparison (see `comparison`) and its operand; 6 `BETWEEN` or
/// 7 `NOT BETWEEN` and its two bounds; 8 `IS NULL`; 9 `IS NOT NULL`. `None` for
/// another code.
fn test(words: &mut impl Iterator<Item = u32>) -> Option<Test> {
    Some(match words.next()? {
        6 => Test::Between(operand(words)?, operand(words)?),
        7 => Test::NotBetween(operand(words)?, operand(words)?),
        8 => Test::IsNull,
        9 => Test::IsNotNull,
        code => Test::Compare(comparison(code)?, operand(words)?),
    })
}

/// Reads filters, up to the end of the words. A filter on a list of values: 0, the
/// level (see `next_level`), a word not 0 for `NOT IN`, the number of values, and each
/// value (see `path_step`). A filter on a measure: 1, the measure (see `next_measure`),
/// the number of its levels and each level, and the test (see `test`). A filter
/// on a column: 2, the level and the test.
fn filters(mut words: impl Iterator<Item = u32>) -> Option<Vec<Filter>> {
    let mut filters = Vec::new();
    while let Some(kind) = words.next() {
        filters.push(match kind {
            0 => {
                let level = next_level(&mut words)?;
                let excluded = words.next()? != 0;
                let count = words.next()?;
                let values = (0..count)
                    .map(|_| path_step(&mut words))
                    .collect::<Option<Vec<_>>>()?;
                Filter::Values {
                    level,
                    values,
                    excluded,
                }
            }
            1 => {
                let measure = next_measure(&mut words)?;
                let count = words.next()?;
                let levels = next_levels(&mut words, count)?;
                let test = test(&mut words)?;
                Filter::Measure {
                    measure,
                    levels,
                    test,
                }
            }
            2 => Filter::Column {
                level: next_level(&mut words)?,
                test: test(&mut words)?,
            },
            _ => return None,
        });
    }
    Some(filters)
}

/// Reads how a measure shows its values, by two words: 0 as they are, 1 as a
/// share of the row total, 2 as a share of the column total, then the digits
/// after the point of a share, at most `MAX_SHARE_DECIMALS` (0 for the values
/// as they are). `None` for another code or more digits.
fn next_show_as(words: &mut impl Iterator<Item = u32>) -> Option<ShowAs> {
    let (code, decimals) = (words.next()?, words.next()?);
    let decimals = u8::try_from(decimals)
        .ok()
        .filter(|&decimals| decimals <= MAX_SHARE_DECIMALS)?;
    match code {
        0 if decimals == 0 => Some(ShowAs::Value),
        1 => Some(ShowAs::RowShare { decimals }),
        2 => Some(ShowAs::ColumnShare { decimals }),
        _ => None,
    }
}

/// Reads a request: the numbers of levels of the rows and of the columns,
/// the number of measures, the levels of the rows, then of the columns (see
/// `next_levels`), then the measures (see `next_measure`), how each one shows
/// its values (see `next_show_as`), the periods without a row each level of the
/// rows, then of the columns, shows (see `next_filling`), then the filters (see
/// `filters`). `None` if the words do not match.
fn request(words: &[u32]) -> Option<Request> {
    let mut words = words.iter().copied();
    let (rows, columns, measures) = (words.next()?, words.next()?, words.next()?);
    let rows = next_levels(&mut words, rows)?;
    let columns = next_levels(&mut words, columns)?;
    let measures = (0..measures)
        .map(|_| next_measure(&mut words))
        .collect::<Option<Vec<_>>>()?;
    let show_as = (0..measures.len())
        .map(|_| next_show_as(&mut words))
        .collect::<Option<Vec<_>>>()?;
    let mut fillings = |levels: usize| {
        (0..levels)
            .map(|_| next_filling(&mut words))
            .collect::<Option<Vec<_>>>()
    };
    let fill_rows = fillings(rows.len())?;
    let fill_columns = fillings(columns.len())?;
    Some(Request {
        rows,
        columns,
        measures,
        show_as,
        fill_rows,
        fill_columns,
        filters: filters(words)?,
    })
}

/// Computes the table of a request of `length` words (`u32`) at `words` (see
/// `request`) on the rows taken in, keeps it in place of the previous one,
/// and writes its shape (`json::shape`) or an error. The same request asked
/// again adds only the rows taken in since to the state of the previous table
/// (`Engine::update`). A refused request keeps the previous table: the page
/// goes on showing it, with the error.
///
/// # Safety
///
/// `words` holds `length` numbers, untouched during the call.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn compute(words: *const u32, length: usize) -> usize {
    // SAFETY: given by the caller.
    let words = unsafe { slice::from_raw_parts(words, length) };
    let request = request(words);
    STATE.with_borrow_mut(|state| {
        let result = match (&mut state.engine, request) {
            (Some(engine), Some(request)) => Some(engine.update(&request)),
            _ => None,
        };
        match result {
            Some(Ok(table)) => {
                state.table = Some(table);
                answer(state, |json, state| {
                    json::shape(json, state.table.as_ref().expect("table just computed"))
                })
            }
            Some(Err(error)) => answer(state, |json, _| json::error(json, &error)),
            None if state.engine.is_none() => {
                answer(state, |json, _| json::state_error(json, "no_result", None))
            }
            None => answer(state, |json, _| json::state_error(json, "request", None)),
        }
    })
}

/// Reads the value of a step of a path: `NULL_STEP` for NULL, otherwise its
/// length in bytes, then one word per byte of its UTF-8 text.
fn path_step(words: &mut impl Iterator<Item = u32>) -> Option<Option<String>> {
    match words.next()? {
        NULL_STEP => Some(None),
        length => {
            let bytes = (0..length)
                .map(|_| words.next().map(|word| word as u8))
                .collect::<Option<Vec<u8>>>()?;
            String::from_utf8(bytes).ok().map(Some)
        }
    }
}

/// Reads the order of an axis: the number of its levels, a word per level (not
/// 0 for descending), then 0 without values that rank it; otherwise 1, the
/// measure, a word for the direction, the number of steps of the path, and each
/// step (see `path_step`).
fn axis_order(words: &mut impl Iterator<Item = u32>) -> Option<AxisOrder> {
    let levels = words.next()?;
    let descending = (0..levels)
        .map(|_| words.next().map(|word| word != 0))
        .collect::<Option<Vec<bool>>>()?;
    let values = match words.next()? {
        0 => None,
        _ => {
            let measure = words.next()? as usize;
            let descending = words.next()? != 0;
            let steps = words.next()?;
            let path = (0..steps)
                .map(|_| path_step(words))
                .collect::<Option<Vec<_>>>()?;
            Some(ValueOrder {
                path,
                measure,
                descending,
            })
        }
    };
    Some(AxisOrder { descending, values })
}

/// Reads the totals of an axis: a word for its grand total (0 to leave it out),
/// the number of its levels, and a word per level for its subtotal (0 to leave
/// it out).
fn totals(words: &mut impl Iterator<Item = u32>) -> Option<Totals> {
    let grand_total = words.next()? != 0;
    let levels = words.next()?;
    let subtotals = (0..levels)
        .map(|_| words.next().map(|word| word != 0))
        .collect::<Option<Vec<bool>>>()?;
    Some(Totals {
        grand_total,
        subtotals,
    })
}

/// Reads what lays a table out: the order of the rows, then that of the columns
/// (see `axis_order`), the form (0 compact, 1 outline, 2 tabular), then the
/// totals of the rows and those of the columns (see `totals`). `None` if the
/// words do not match.
fn arrangement(words: &[u32]) -> Option<(Order, Layout)> {
    let mut words = words.iter().copied();
    let rows = axis_order(&mut words)?;
    let columns = axis_order(&mut words)?;
    let form = match words.next()? {
        0 => Form::Compact,
        1 => Form::Outline,
        2 => Form::Tabular,
        _ => return None,
    };
    let layout = Layout {
        form,
        rows: totals(&mut words)?,
        columns: totals(&mut words)?,
    };
    words
        .next()
        .is_none()
        .then_some((Order { rows, columns }, layout))
}

/// Lays the last table computed out again, by `length` words (`u32`) at `words`
/// (see `arrangement`), without computing anything. Writes its shape
/// (`json::shape`), which the totals change, or an error.
///
/// # Safety
///
/// `words` holds `length` numbers, untouched during the call.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn lay_out(words: *const u32, length: usize) -> usize {
    // SAFETY: given by the caller.
    let words = unsafe { slice::from_raw_parts(words, length) };
    let arrangement = arrangement(words);
    STATE.with_borrow_mut(|state| {
        let result = match (&state.engine, &mut state.table, arrangement) {
            (Some(engine), Some(table), Some((order, layout))) => {
                Some(table.lay_out(engine, &order, &layout))
            }
            _ => None,
        };
        answer(state, |json, state| match result {
            Some(Ok(())) => json::shape(json, state.table.as_ref().expect("table just laid out")),
            Some(Err(error)) => json::error(json, &error),
            None if state.table.is_none() => json::state_error(json, "no_table", None),
            None => json::state_error(json, "request", None),
        })
    })
}

/// Reads a column of values named by its values: its measure, the number of
/// steps of the path of its node, and each step (see `path_step`).
fn named_column(words: &mut impl Iterator<Item = u32>) -> Option<(Vec<Option<String>>, usize)> {
    let measure = words.next()? as usize;
    let steps = words.next()?;
    let path = (0..steps)
        .map(|_| path_step(words))
        .collect::<Option<Vec<_>>>()?;
    Some((path, measure))
}

/// Reads columns of values named by their values: their number, then each
/// one (see `named_column`). `None` if the words do not match.
fn named_columns(words: &[u32]) -> Option<Vec<(Vec<Option<String>>, usize)>> {
    let mut words = words.iter().copied();
    let count = words.next()?;
    let columns = (0..count)
        .map(|_| named_column(&mut words))
        .collect::<Option<Vec<_>>>()?;
    words.next().is_none().then_some(columns)
}

/// Writes the position of columns of values in the last table laid out,
/// named by `length` words (`u32`) at `words` (see `named_columns`):
/// `null` for a column the table does not show (`json::positions`), or an
/// error. The page places by them the columns it has widened.
///
/// # Safety
///
/// `words` holds `length` numbers, untouched during the call.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn columns_at(words: *const u32, length: usize) -> usize {
    // SAFETY: given by the caller.
    let words = unsafe { slice::from_raw_parts(words, length) };
    let columns = named_columns(words);
    STATE.with_borrow_mut(|state| {
        let positions = match (&state.engine, &state.table, columns) {
            (Some(engine), Some(table), Some(columns)) => Some(
                columns
                    .iter()
                    .map(|(path, measure)| table.column_at(engine, path, *measure))
                    .collect::<Vec<_>>(),
            ),
            _ => None,
        };
        answer(state, |json, state| match positions {
            Some(positions) => json::positions(json, &positions),
            None if state.table.is_none() => json::state_error(json, "no_table", None),
            None => json::state_error(json, "request", None),
        })
    })
}

/// Writes the lengths of the texts of the columns of values of the last table
/// laid out, in characters (`json::text_lengths`): the page fits their widths
/// by them. A NULL counts `null_length` characters and a total `total_length`,
/// as the page writes them.
#[unsafe(no_mangle)]
pub extern "C" fn text_lengths(null_length: usize, total_length: usize) -> usize {
    STATE.with_borrow_mut(|state| {
        answer(state, |json, state| match (&state.engine, &state.table) {
            (Some(engine), Some(table)) => {
                json::text_lengths(json, &table.text_lengths(engine, null_length, total_length))
            }
            _ => json::state_error(json, "no_table", None),
        })
    })
}

/// Writes a window of the last table computed: lines `first_line` to
/// `end_line` (excluded), columns of values `first_column` to `end_column`
/// (excluded), both bounded by the table (`json::window`).
#[unsafe(no_mangle)]
pub extern "C" fn window(
    first_line: usize,
    end_line: usize,
    first_column: usize,
    end_column: usize,
) -> usize {
    STATE.with_borrow_mut(|state| {
        answer(state, |json, state| match (&state.engine, &state.table) {
            (Some(engine), Some(table)) => json::window(
                json,
                engine,
                table,
                first_line..end_line,
                first_column..end_column,
            ),
            _ => json::state_error(json, "no_table", None),
        })
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Words of the layout of a table just computed: compact form, every total
    /// of both axes.
    const FIRST_LAYOUT: [u32; 5] = [0, 1, 0, 1, 0];

    /// Last answer written.
    fn output(length: usize) -> String {
        STATE.with_borrow(|state| {
            assert_eq!(state.output.len(), length);
            state.output.clone()
        })
    }

    /// Copies the cells of a column, in one block.
    fn append_column(column: usize, cells: &[Option<&str>]) -> usize {
        let mut bytes = Vec::new();
        let mut offsets = vec![0u32];
        let mut valid = Vec::new();
        for cell in cells {
            bytes.extend_from_slice(cell.unwrap_or("").as_bytes());
            offsets.push(bytes.len() as u32);
            valid.push(u8::from(cell.is_some()));
        }
        // SAFETY: the three slices hold what `append` reads.
        unsafe {
            append(
                column,
                bytes.as_ptr(),
                bytes.len(),
                offsets.as_ptr(),
                valid.as_ptr(),
                cells.len(),
            )
        }
    }

    #[test]
    fn a_table_asked_during_the_copy_follows_the_rows_taken_in() {
        let families = [0u8, 1];
        // SAFETY: two families.
        unsafe { begin(families.as_ptr(), 2) };
        assert_eq!(append_column(0, &[Some("Nord"), Some("Sud")]), 0);
        assert_eq!(append_column(1, &[Some("1.5"), None]), 0);
        assert_eq!(output(grow()), r#"{"rows":2,"dropped":[]}"#);
        // Rows: column 0; measures: COUNT(*), SUM(column 1), as they are.
        let words = [1u32, 0, 2, 0, 0, 0, 0, 0, 2, 1, 0, 0, 0, 0, 0, 0];
        // SAFETY: the words.
        let length = unsafe { compute(words.as_ptr(), words.len()) };
        assert!(output(length).ends_with(r#""groups":2,"rows":2}"#));

        // A row that every column does not hold yet is not taken in.
        assert_eq!(append_column(0, &[Some("Nord"), Some("Est")]), 0);
        assert_eq!(append_column(1, &[Some("2")]), 0);
        assert_eq!(output(grow()), r#"{"rows":3,"dropped":[]}"#);
        let kept = [0u32, 2];
        // SAFETY: two row numbers.
        let length = unsafe { set_kept(kept.as_ptr(), kept.len(), 0) };
        assert_eq!(output(length), "{}");
        assert_eq!(append_column(1, &[Some("4")]), 0);
        assert_eq!(output(grow()), r#"{"rows":4,"dropped":[]}"#);
        let kept = [3u32];
        // SAFETY: one row number.
        let length = unsafe { extend_kept(kept.as_ptr(), kept.len()) };
        assert_eq!(output(length), "{}");
        // SAFETY: the words.
        let length = unsafe { compute(words.as_ptr(), words.len()) };
        assert!(output(length).ends_with(r#""groups":2,"rows":3}"#));
        let length = window(0, 10, 0, 10);
        assert!(
            output(length).ends_with(r#""cells":[["1","4.0"],["2","3.5"],["3","7.5"]]}"#),
            "Est, Nord, total, on the scale of the column"
        );

        assert_eq!(finish(), 0);
        let length = append_column(0, &[Some("Ouest")]);
        assert_eq!(output(length), r#"{"error":{"kind":"not_loading"}}"#);
        assert_eq!(output(finish()), r#"{"error":{"kind":"not_loading"}}"#);
    }

    #[test]
    fn a_result_is_copied_then_computed_then_read_by_windows() {
        let families = [0u8, 1];
        // SAFETY: two families.
        unsafe { begin(families.as_ptr(), 2) };
        assert_eq!(
            append_column(0, &[Some("Nord"), Some("Sud"), Some("Nord")]),
            0
        );
        assert_eq!(append_column(1, &[Some("1.5"), None, Some("2")]), 0);
        assert_eq!(finish(), 0);

        let length = unsafe { distinct([0u32, 0].as_ptr(), 2) };
        assert_eq!(output(length), r#"["Nord","Sud"]"#);
        let length = unsafe { distinct([0u32, 99].as_ptr(), 2) };
        assert_eq!(output(length), r#"{"error":{"kind":"request"}}"#);
        let ranks = [1u32, 0];
        // SAFETY: two ranks.
        let length = unsafe { set_ranks(0, ranks.as_ptr(), 2) };
        assert_eq!(output(length), "{}");

        // Rows: column 0; measures: COUNT(*), SUM(column 1), as they are.
        let words = [1u32, 0, 2, 0, 0, 0, 0, 0, 2, 1, 0, 0, 0, 0, 0, 0];
        // SAFETY: the words.
        let length = unsafe { compute(words.as_ptr(), words.len()) };
        assert_eq!(
            output(length),
            r#"{"lines":3,"columns":2,"rowLevels":1,"columnLevels":0,"groups":2,"rows":3}"#
        );
        let length = window(0, 10, 0, 10);
        assert_eq!(
            output(length),
            concat!(
                r#"{"lines":[{"depth":1,"label":"Sud","path":["Sud"],"shared":0},{"depth":1,"label":"Nord","path":["Nord"],"shared":0},{"depth":0,"label":null,"path":[],"shared":0}],"#,
                r#""columns":[{"node":0,"path":[],"total":false,"measure":0},{"node":0,"path":[],"total":false,"measure":1}],"#,
                r#""cells":[["1",null],["2","3.5"],["3","3.5"]]}"#
            )
        );
        // A NULL counts 4 characters, a total 5; no level of columns, no label.
        let length = text_lengths(4, 5);
        assert_eq!(output(length), r#"{"values":[1,4],"labels":[0,0]}"#);

        let kept = [1u32];
        // SAFETY: one row number.
        let length = unsafe { set_kept(kept.as_ptr(), 1, 0) };
        assert_eq!(output(length), "{}");
        // SAFETY: the words.
        let length = unsafe { compute(words.as_ptr(), words.len()) };
        assert!(output(length).ends_with(r#""groups":1,"rows":1}"#));

        let sum_of_text = [0u32, 0, 1, 2, 0, 0, 0, 0];
        // SAFETY: the words.
        let length = unsafe { compute(sum_of_text.as_ptr(), sum_of_text.len()) };
        assert_eq!(
            output(length),
            r#"{"error":{"kind":"not_numeric","measure":0}}"#
        );
        let length = window(0, 1, 0, 1);
        assert_eq!(
            output(length),
            concat!(
                r#"{"lines":[{"depth":1,"label":"Sud","path":["Sud"],"shared":0}],"#,
                r#""columns":[{"node":0,"path":[],"total":false,"measure":0}],"#,
                r#""cells":[["1"]]}"#
            )
        );
    }

    #[test]
    fn a_sort_lays_the_table_out_again_without_a_new_computation() {
        let families = [0u8, 1];
        // SAFETY: two families.
        unsafe { begin(families.as_ptr(), 2) };
        assert_eq!(append_column(0, &[Some("a"), Some("b"), None]), 0);
        assert_eq!(append_column(1, &[Some("3"), Some("1"), Some("2")]), 0);
        assert_eq!(finish(), 0);

        let no_table = [0u32, 0, 0, 0, 0, 1, 0, 1, 0];
        // SAFETY: nine words.
        let length = unsafe { lay_out(no_table.as_ptr(), no_table.len()) };
        assert_eq!(output(length), r#"{"error":{"kind":"no_table"}}"#);

        // Rows: column 0; measure: SUM(column 1).
        let words = [1u32, 0, 1, 0, 0, 2, 1, 0, 0, 0, 0];
        // SAFETY: the words.
        unsafe { compute(words.as_ptr(), words.len()) };
        // Lines by the grand total, measure 0, ascending; columns as they are.
        let by_value = [[1u32, 0, 1, 0, 0, 0, 0, 0].as_slice(), &FIRST_LAYOUT].concat();
        // SAFETY: thirteen words.
        let length = unsafe { lay_out(by_value.as_ptr(), by_value.len()) };
        assert_eq!(
            output(length),
            r#"{"lines":4,"columns":1,"rowLevels":1,"columnLevels":0,"groups":3,"rows":3}"#
        );
        let labels = || {
            let length = window(0, 4, 0, 0);
            let text = output(length);
            text.split(r#""label":"#)
                .skip(1)
                .map(|part| part.split(',').next().unwrap().to_owned())
                .collect::<Vec<_>>()
        };
        assert_eq!(labels(), [r#""b""#, "null", r#""a""#, "null"]);

        // The level of the rows in descending order: NULL comes last.
        let descending = [[1u32, 1, 0, 0, 0].as_slice(), &FIRST_LAYOUT].concat();
        // SAFETY: the words.
        unsafe { lay_out(descending.as_ptr(), descending.len()) };
        assert_eq!(labels(), [r#""b""#, r#""a""#, "null", "null"]);

        // Tabular form, without the grand total of the rows: the shape follows.
        let tabular = [0u32, 0, 0, 0, 2, 0, 0, 1, 0];
        // SAFETY: nine words.
        let length = unsafe { lay_out(tabular.as_ptr(), tabular.len()) };
        assert_eq!(
            output(length),
            r#"{"lines":3,"columns":1,"rowLevels":1,"columnLevels":0,"groups":3,"rows":3}"#
        );

        let wrong = [1u32, 0, 0, 0, 0, 7];
        // SAFETY: six words.
        let length = unsafe { lay_out(wrong.as_ptr(), wrong.len()) };
        assert_eq!(output(length), r#"{"error":{"kind":"request"}}"#);
    }

    #[test]
    fn the_columns_named_by_their_values_give_their_position() {
        let families = [0u8, 1];
        // SAFETY: two families.
        unsafe { begin(families.as_ptr(), 2) };
        assert_eq!(append_column(0, &[Some("a"), Some("b"), None]), 0);
        assert_eq!(append_column(1, &[Some("3"), Some("1"), Some("2")]), 0);
        assert_eq!(finish(), 0);
        let named = [1u32, 0, 1, 1, 97];
        // SAFETY: five words.
        let length = unsafe { columns_at(named.as_ptr(), named.len()) };
        assert_eq!(output(length), r#"{"error":{"kind":"no_table"}}"#);

        // Columns: column 0; measure: SUM(column 1). Columns NULL, a, b, total.
        let words = [0u32, 1, 1, 0, 0, 2, 1, 0, 0, 0, 0];
        // SAFETY: the words.
        unsafe { compute(words.as_ptr(), words.len()) };
        // b, NULL, the grand total, a column of a measure the table lacks, c.
        let named = [
            5u32, 0, 1, 1, 98, 0, 1, NULL_STEP, 0, 0, 1, 1, 1, 97, 0, 1, 1, 99,
        ];
        // SAFETY: eighteen words.
        let length = unsafe { columns_at(named.as_ptr(), named.len()) };
        assert_eq!(output(length), "[2,0,3,null,null]");
        let none = [0u32];
        // SAFETY: one word.
        let length = unsafe { columns_at(none.as_ptr(), none.len()) };
        assert_eq!(output(length), "[]");

        let refused = |words: &[u32]| named_columns(words).is_none();
        assert!(refused(&[]));
        assert!(refused(&[1, 0]));
        assert!(refused(&[1, 0, 1, 2, 97]));
        assert!(refused(&[0, 0]));
        // SAFETY: two words.
        let length = unsafe { columns_at([2u32, 0].as_ptr(), 2) };
        assert_eq!(output(length), r#"{"error":{"kind":"request"}}"#);
    }

    #[test]
    fn an_order_reads_the_path_of_a_node() {
        let text = "é";
        let mut words = vec![0u32, 1, 2, 1, 2, NULL_STEP, text.len() as u32];
        words.extend(text.bytes().map(u32::from));
        words.extend([0, 0]);
        words.extend(FIRST_LAYOUT);
        let (order, layout) = arrangement(&words).unwrap();
        assert_eq!(layout, Layout::default());
        assert_eq!(order.columns, AxisOrder::default());
        assert_eq!(
            order.rows,
            AxisOrder {
                descending: vec![],
                values: Some(ValueOrder {
                    path: vec![None, Some(text.to_owned())],
                    measure: 2,
                    descending: true,
                }),
            }
        );
    }

    #[test]
    fn a_layout_reads_its_form_and_the_totals_of_each_axis() {
        let (_, layout) = arrangement(&[0, 0, 0, 0, 1, 0, 2, 1, 0, 1, 1, 0]).unwrap();
        assert_eq!(
            layout,
            Layout {
                form: Form::Outline,
                rows: Totals {
                    grand_total: false,
                    subtotals: vec![true, false],
                },
                columns: Totals {
                    grand_total: true,
                    subtotals: vec![false],
                },
            }
        );
    }

    #[test]
    fn arrangements_that_do_not_match_their_words_are_refused() {
        let refused = |words: &[u32]| arrangement(words).is_none();
        assert!(refused(&[0, 0]));
        assert!(refused(&[0, 0, 0, 0]));
        assert!(refused(&[2, 1, 0, 0, 0]));
        assert!(refused(&[0, 1, 0, 0, 1, 5, 97, 0, 0]));
        // A text that is not UTF-8.
        assert!(refused(&[0, 1, 0, 0, 1, 1, 0xFF, 0, 0]));
        // An unknown form, totals cut short, a word too many.
        assert!(refused(&[0, 0, 0, 0, 3, 1, 0, 1, 0]));
        assert!(refused(&[0, 0, 0, 0, 0, 1, 2, 1, 1, 0]));
        assert!(refused(&[0, 0, 0, 0, 0, 1, 0, 1, 0, 9]));
    }

    #[test]
    fn a_level_reads_a_precision_of_its_dates() {
        let read = request(&[1, 1, 0, 3, 4, 7, 0, 0, 0]).unwrap();
        assert_eq!(
            read.rows,
            [Level {
                column: 3,
                precision: Some(Precision::Period(Unit::Week)),
            }]
        );
        assert_eq!(read.columns, [Level::from(7)]);
        let times: Vec<_> = (6..=10)
            .map(|code| request(&[1, 0, 0, 2, code, 0]).unwrap().rows[0].precision)
            .collect();
        assert_eq!(
            times,
            [
                Some(Precision::Period(Unit::Hour)),
                Some(Precision::Period(Unit::Minute)),
                Some(Precision::Period(Unit::Second)),
                Some(Precision::Period(Unit::Millisecond)),
                Some(Precision::Period(Unit::Microsecond)),
            ]
        );
        assert!(request(&[1, 0, 0, 2, 99, 0]).is_none());
    }

    #[test]
    fn a_level_reads_a_free_slice_or_a_part_of_its_dates() {
        let precision = |words: &[u32]| {
            let words = [&[1, 0, 0, 2], words, &[0]].concat();
            request(&words).map(|read| read.rows[0].precision)
        };
        let slice = |origin| Precision::Slice(Slice::new(15, Unit::Minute, origin).unwrap());
        assert_eq!(precision(&[14, 15, 7, NULL_STEP]), Some(Some(slice(None))));
        let from: Vec<u32> = "2026-01-04".bytes().map(u32::from).collect();
        let words = [&[14, 15, 7, 10][..], &from].concat();
        let origin = Instant::parse("2026-01-04");
        assert_eq!(precision(&words), Some(Some(slice(origin))));
        assert_eq!(precision(&[25]), Some(Some(Precision::Part(Part::Weekday))));
        assert_eq!(
            precision(&[11]),
            Some(Some(Precision::Period(Unit::Century)))
        );
        // An empty slice, an unknown unit, an origin that is not a date.
        assert_eq!(precision(&[14, 0, 7, NULL_STEP]), None);
        assert_eq!(precision(&[14, 1, 20, NULL_STEP]), None);
        assert_eq!(precision(&[14, 1, 7, 1, 97]), None);
    }

    #[test]
    fn a_level_reads_the_classes_of_its_numbers() {
        let precision = |words: &[u32]| {
            let words = [&[1, 0, 0, 2], words, &[0]].concat();
            request(&words).map(|read| read.rows[0].precision)
        };
        let number = |text| Decimal::parse(text).unwrap();
        let by_width = Classes::by_width(number("0.5"), None, Some(number("9"))).unwrap();
        let words = [15, 0, 3, 48, 46, 53, NULL_STEP, 1, 57];
        assert_eq!(precision(&words), Some(Some(Precision::Classes(by_width))));
        let by_count = Classes::by_count(20, None, None).unwrap();
        let words = [15, 1, 20, NULL_STEP, NULL_STEP];
        assert_eq!(precision(&words), Some(Some(Precision::Classes(by_count))));
        // No class, a width of 0, a bound that is not a number, an unknown kind.
        assert_eq!(precision(&[15, 1, 0, NULL_STEP, NULL_STEP]), None);
        assert_eq!(precision(&[15, 0, 1, 48, NULL_STEP, NULL_STEP]), None);
        assert_eq!(precision(&[15, 1, 20, 1, 97, NULL_STEP]), None);
        assert_eq!(precision(&[15, 2, 20, NULL_STEP, NULL_STEP]), None);
    }

    #[test]
    fn a_level_reads_the_periods_without_a_row_it_shows() {
        let read = |words: &[u32]| {
            let words = [&[0, 1, 0, 2, 3], words].concat();
            request(&words).map(|read| read.fill_columns[0])
        };
        let none = [NULL_STEP, NULL_STEP];
        let filling = |value| {
            Some(Some(Filling {
                value,
                ..Filling::default()
            }))
        };
        assert_eq!(read(&[0]), Some(None));
        assert_eq!(read(&[1, none[0], none[1]]), filling(EmptyValue::Measure));
        assert_eq!(read(&[2, none[0], none[1]]), filling(EmptyValue::Null));
        // 1.5
        assert_eq!(
            read(&[3, 3, 49, 46, 53, none[0], none[1]]),
            filling(EmptyValue::Number(15, 1))
        );
        // A text that is not a number, a bound missing, an unknown value.
        assert_eq!(read(&[3, 1, 97, none[0], none[1]]), None);
        assert_eq!(read(&[1, none[0]]), None);
        assert_eq!(read(&[4, none[0], none[1]]), None);
    }

    #[test]
    fn a_period_without_a_row_reaches_the_page_with_its_mark() {
        let families = [3u8];
        // SAFETY: one family.
        unsafe { begin(families.as_ptr(), 1) };
        assert_eq!(
            append_column(0, &[Some("2026-01-05"), Some("2026-03-05")]),
            0
        );
        assert_eq!(finish(), 0);
        // Rows: column 0 by month, with its periods without a row; COUNT(*).
        let words = [1u32, 0, 1, 0, 3, 0, 0, 0, 0, 0, 1, NULL_STEP, NULL_STEP];
        // SAFETY: thirteen words.
        let length = unsafe { compute(words.as_ptr(), words.len()) };
        assert!(
            output(length).starts_with(r#"{"lines":4,"#),
            "{}",
            output(length)
        );
        let answer = output(window(1, 2, 0, 1));
        assert!(
            answer.contains(
                r#"{"depth":1,"label":"2026-02","path":["2026-02"],"shared":0,"absent":true}"#
            ),
            "{answer}"
        );
        assert!(answer.ends_with(r#""cells":[["0"]]}"#), "{answer}");
    }

    #[test]
    fn a_request_reads_its_filters() {
        let text = "é";
        let bytes = || text.bytes().map(u32::from);
        // Measure: COUNT(*). Filters: column 2 NOT IN (NULL, 'é'), SUM(column 4)
        // >= 'é' at the level of column 3, by month, then column 3 by year BETWEEN
        // 'é' AND 'é', and column 1 IS NOT NULL.
        let mut words = vec![
            0u32,
            0,
            1,
            0,
            0,
            0,
            0,
            0,
            0,
            2,
            0,
            1,
            2,
            NULL_STEP,
            text.len() as u32,
        ];
        words.extend(bytes());
        words.extend([1, 2, 4, 0, 1, 3, 3, 5, text.len() as u32]);
        words.extend(bytes());
        words.extend([2, 3, 1, 6, text.len() as u32]);
        words.extend(bytes());
        words.push(text.len() as u32);
        words.extend(bytes());
        words.extend([2, 1, 0, 9]);
        let value = || text.to_owned();
        assert_eq!(
            request(&words).unwrap().filters,
            [
                Filter::Values {
                    level: 2.into(),
                    values: vec![None, Some(value())],
                    excluded: true,
                },
                Filter::Measure {
                    measure: Measure::Sum(4),
                    levels: vec![Level {
                        column: 3,
                        precision: Some(Precision::Period(Unit::Month)),
                    }],
                    test: Test::Compare(Comparison::GreaterOrEqual, value()),
                },
                Filter::Column {
                    level: Level {
                        column: 3,
                        precision: Some(Precision::Period(Unit::Year)),
                    },
                    test: Test::Between(value(), value()),
                },
                Filter::Column {
                    level: 1.into(),
                    test: Test::IsNotNull,
                },
            ]
        );
    }

    #[test]
    fn a_request_reads_each_test() {
        let tested = |words: &[u32]| {
            let mut all = vec![0u32, 0, 1, 0, 0, 0, 0, 0, 2, 0, 0];
            all.extend_from_slice(words);
            match request(&all).unwrap().filters.remove(0) {
                Filter::Column { test, .. } => test,
                other => panic!("{other:?}"),
            }
        };
        let a = || "a".to_owned();
        assert_eq!(tested(&[0, 1, 97]), Test::Compare(Comparison::Equal, a()));
        assert_eq!(tested(&[6, 1, 97, 1, 97]), Test::Between(a(), a()));
        assert_eq!(tested(&[7, 1, 97, 1, 97]), Test::NotBetween(a(), a()));
        assert_eq!(tested(&[8]), Test::IsNull);
        assert_eq!(tested(&[9]), Test::IsNotNull);
    }

    #[test]
    fn filters_that_do_not_match_their_words_are_refused() {
        // An unknown kind, a missing value, an unknown test, a NULL operand, a
        // missing bound, an unknown precision, a precision of a sum.
        assert!(request(&[0, 0, 1, 0, 0, 0, 0, 0, 7]).is_none());
        assert!(request(&[0, 0, 1, 0, 0, 0, 0, 0, 0, 2, 0, 0, 1]).is_none());
        assert!(request(&[0, 0, 1, 0, 0, 0, 0, 0, 1, 0, 0, 0, 0, 10, 0]).is_none());
        assert!(request(&[0, 0, 1, 0, 0, 0, 0, 0, 1, 0, 0, 0, 0, 0, NULL_STEP]).is_none());
        assert!(request(&[0, 0, 1, 0, 0, 0, 0, 0, 2, 0, 0, 6, 1, 97]).is_none());
        assert!(request(&[0, 0, 1, 0, 0, 0, 0, 0, 2, 0, 99, 8]).is_none());
        assert!(request(&[0, 0, 1, 0, 0, 0, 0, 0, 1, 2, 1, 3, 0, 8]).is_none());
    }

    #[test]
    fn requests_that_do_not_match_their_words_are_refused() {
        assert_eq!(
            request(&[0, 0, 1, 0, 0, 0, 0, 0]).unwrap().measures,
            [Measure::CountStar]
        );
        assert_eq!(
            request(&[0, 0, 1, 3, 4, 0, 0, 0]).unwrap().measures,
            [Measure::CountDistinct(4.into())]
        );
        assert_eq!(
            request(&[
                0, 0, 5, 4, 1, 0, 5, 2, 0, 6, 3, 0, 7, 4, 0, 8, 5, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0
            ])
            .unwrap()
            .measures,
            [
                Measure::SumDistinct(1),
                Measure::Avg(2),
                Measure::AvgDistinct(3),
                Measure::Min(4.into()),
                Measure::Max(5.into()),
            ]
        );
        // COUNT(DISTINCT), MIN and MAX read the periods of a precision.
        let month = |column| Level {
            column,
            precision: Some(Precision::Period(Unit::Month)),
        };
        assert_eq!(
            request(&[0, 0, 3, 3, 1, 3, 7, 2, 3, 8, 4, 3, 0, 0, 0, 0, 0, 0])
                .unwrap()
                .measures,
            [
                Measure::CountDistinct(month(1)),
                Measure::Min(month(2)),
                Measure::Max(month(4)),
            ]
        );
        assert!(request(&[1, 0]).is_none());
        assert!(request(&[1, 0, 0]).is_none());
        assert!(request(&[0, 0, 1, 10, 0, 0]).is_none());
        assert!(request(&[0, 0, 1, 0, 0]).is_none());
        // Only COUNT(DISTINCT), MIN and MAX take a precision.
        for kind in [0, 1, 2, 4, 5, 6] {
            assert!(request(&[0, 0, 1, kind, 0, 3]).is_none(), "{kind}");
        }
        assert!(request(&[1, 0, 0, 0]).is_none());
        assert!(request(&[1, 0, 0, 0, 99, 0]).is_none());
    }

    #[test]
    fn a_measure_reads_how_it_shows_its_values() {
        // SUM(column 1) as a share of the row total, 2 digits; COUNT(*) as a
        // share of the column total, 6 digits; COUNT(column 2) as it is.
        let words = [0, 0, 3, 2, 1, 0, 0, 0, 0, 1, 2, 0, 1, 2, 2, 6, 0, 0];
        assert_eq!(
            request(&words).unwrap().show_as,
            [
                ShowAs::RowShare { decimals: 2 },
                ShowAs::ColumnShare { decimals: 6 },
                ShowAs::Value,
            ]
        );
        // An unknown code, 7 digits, digits of the values as they are, a word
        // missing.
        assert!(request(&[0, 0, 1, 0, 0, 0, 3, 0]).is_none());
        assert!(request(&[0, 0, 1, 0, 0, 0, 1, 7]).is_none());
        assert!(request(&[0, 0, 1, 0, 0, 0, 0, 1]).is_none());
        assert!(request(&[0, 0, 1, 0, 0, 0, 0]).is_none());
    }

    #[test]
    fn a_share_reaches_the_page_as_its_text() {
        let families = [0u8, 1];
        // SAFETY: two families.
        unsafe { begin(families.as_ptr(), 2) };
        assert_eq!(append_column(0, &[Some("a"), Some("b"), Some("b")]), 0);
        assert_eq!(append_column(1, &[Some("1"), Some("1"), Some("2")]), 0);
        assert_eq!(finish(), 0);
        // Rows: column 0; measure: SUM(column 1), share of the column total, 1 digit.
        let words = [1u32, 0, 1, 0, 0, 2, 1, 0, 2, 1, 0];
        // SAFETY: the words.
        unsafe { compute(words.as_ptr(), words.len()) };
        let length = window(0, 3, 0, 1);
        assert!(
            output(length).ends_with(
                "\"cells\":[[\"25.0\u{202F}%\"],[\"75.0\u{202F}%\"],[\"100.0\u{202F}%\"]]}"
            ),
            "{}",
            output(length)
        );
        // MIN(column 1) has no share.
        let words = [1u32, 0, 1, 0, 0, 7, 1, 0, 1, 0, 0];
        // SAFETY: the words.
        let length = unsafe { compute(words.as_ptr(), words.len()) };
        assert_eq!(output(length), r#"{"error":{"kind":"share","measure":0}}"#);
    }

    #[test]
    fn a_group_concat_reads_its_settings_after_its_column() {
        // GROUP_CONCAT(DISTINCT col 2 (month) ORDER BY col 1 DESC, col 3
        // SEPARATOR '; ' LIMIT 5 OFFSET 1) in 1000 bytes, then COUNT(*).
        let words = [
            0, 0, 2, 9, 2, 3, 1, 2, 1, 1, 3, 0, 2, 59, 32, 1, 5, 1000, 0, 0, 0, 0, 0, 0, 0,
        ];
        let concat = Concat {
            level: Level {
                column: 2,
                precision: Some(Precision::Period(Unit::Month)),
            },
            distinct: true,
            order: vec![
                ConcatKey {
                    column: 1,
                    descending: true,
                },
                ConcatKey {
                    column: 3,
                    descending: false,
                },
            ],
            separator: "; ".to_owned(),
            offset: 1,
            limit: Some(5),
            max_bytes: 1000,
        };
        assert_eq!(
            request(&words).unwrap().measures,
            [Measure::GroupConcat(Box::new(concat)), Measure::CountStar]
        );
        // Without LIMIT, in a filter that tests whether it is NULL.
        let measure = [9, 0, 0, 0, 0, 1, 44, 0, NO_LIMIT, 50];
        let words = [&[0, 0, 1][..], &measure, &[0, 0, 1], &measure, &[0, 8]].concat();
        let read = request(&words).unwrap();
        let Measure::GroupConcat(concat) = &read.measures[0] else {
            panic!("{:?}", read.measures);
        };
        assert_eq!((concat.limit, concat.separator.as_str()), (None, ","));
        assert!(matches!(
            &read.filters[..],
            [Filter::Measure {
                measure: Measure::GroupConcat(_),
                test: Test::IsNull,
                ..
            }]
        ));
        // A NULL separator, a word missing.
        assert!(request(&[0, 0, 1, 9, 0, 0, 0, 0, NULL_STEP, 0, NO_LIMIT, 50]).is_none());
        assert!(request(&[0, 0, 1, 9, 0, 0, 0, 0, 1, 44, 0, NO_LIMIT]).is_none());
    }
}
