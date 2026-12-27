//! Dates of a level of the Pivoteur: what a level keeps of the dates of its
//! column, its precision (`precision`), one group per period, in the order of
//! time (`level`), each named by a label (`labels`): a period, from the century
//! to the microsecond, a free slice such as 15 minutes, or a part of the date,
//! all years together, such as its day of the week.
//!
//! A date is read in the text of its cell, by the civil calendar (`calendar`). A
//! precision of the day or coarser leaves out the time and the time zone that may
//! follow it. A precision of the time reads the time as it is written, `HH:MM:SS`
//! and its fraction, truncated to its unit, as `DATE_TRUNC` does: `10:30:15.9` falls in
//! the second `10:30:15`. It leaves out the time zone. A date written without a
//! time falls at midnight, `2026-01-15` in the hour `2026-01-15 00:00:00`; a time
//! that is not one of the day, such as `25:00:00`, has no period at such a
//! precision.
//!
//! The calendar holds the years 0001 to 9999, as in ANSI SQL. A cell outside of
//! it has no period, and stops the computation when a row taken into account
//! holds it: a date without a day in the calendar, which MySQL and MariaDB can
//! hold (`0000-00-00`, `2026-03-00`, `2026-02-30`) and which the servers read
//! each in their own way (`docs/reference/SQL-COMPARISON.md`, section 3.12), a date before
//! the Christian era (PostgreSQL, DuckDB), `infinity`, any other text.
//!
//! A filter compares dates, instants, hours and periods as their text, once their
//! form is checked (`comparable`, `is_label`): that form makes the order of the
//! text the order of time.

mod calendar;
mod labels;
mod level;
mod precision;

pub use calendar::Instant;
pub(crate) use calendar::comparable;
pub(crate) use labels::is_label;
pub(crate) use level::DerivedLevel;
pub(crate) use precision::Ancestor;
#[cfg(test)]
pub(crate) use precision::Periods;
pub use precision::{Part, Precision, Slice, Unit};

#[cfg(test)]
mod tests;
