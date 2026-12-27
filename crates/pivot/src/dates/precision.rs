//! What a level keeps of the dates of its column (`Precision`): a period of the
//! calendar, a free slice of time, or a part of the date, all years together.
//!
//! Periods and free slices follow one rule, that of `time_bucket` in DuckDB
//! (`docs/reference/SQL-COMPARISON.md`, section 3.24): every slice lasts the
//! same number of units, counted without a break from an origin, 2000-01-01 for
//! months and longer units, 2000-01-03, a Monday, for the others. A period is a
//! slice of one unit. Each one has a number, so that the next one is the next
//! number, whether a date falls in it or not.

use super::calendar::{CellDate, DAY, FIRST_DAY, Instant, LAST_DAY, days_from_civil, iso_week};
use super::calendar::{civil_from_days, weekday};
use super::labels;
use crate::classes::{Classes, Classing};

/// Unit of time, from the longest to the shortest.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Unit {
    /// Century, which starts with a year that ends in `00`: `20XX`.
    Century,
    /// Decade: `202X`.
    Decade,
    /// Year of the calendar, that of the date: `2027` for 2027-01-01.
    Year,
    /// Half of a year: `2026-H1`.
    Half,
    /// Quarter of the calendar: `2026-T2`.
    Quarter,
    /// Month of the calendar: `2026-01`.
    Month,
    /// ISO week, which starts on Monday: `2026-S53` for 2027-01-01.
    Week,
    /// Day, without the time: `2026-01-15`.
    Date,
    /// Hour of an instant, its minutes and seconds at 0: `2026-01-15 10:00:00`.
    Hour,
    /// Minute of an instant, its seconds at 0: `2026-01-15 10:30:00`.
    Minute,
    /// Second of an instant, without its fraction: `2026-01-15 10:30:15`.
    Second,
    /// Millisecond of an instant, as a `TIMESTAMP(3)`: `2026-01-15 10:30:15.123`.
    Millisecond,
    /// Microsecond of an instant, as a `TIMESTAMP(6)`:
    /// `2026-01-15 10:30:15.123456`.
    Microsecond,
}

impl Unit {
    /// Months of a unit longer than a week.
    fn months(self) -> Option<i64> {
        match self {
            Unit::Century => Some(1200),
            Unit::Decade => Some(120),
            Unit::Year => Some(12),
            Unit::Half => Some(6),
            Unit::Quarter => Some(3),
            Unit::Month => Some(1),
            _ => None,
        }
    }

    /// Microseconds of a unit of a week or shorter, 0 for a longer one.
    pub(super) fn micros(self) -> i64 {
        match self {
            Unit::Week => 7 * DAY,
            Unit::Date => DAY,
            Unit::Hour => 3_600_000_000,
            Unit::Minute => 60_000_000,
            Unit::Second => 1_000_000,
            Unit::Millisecond => 1_000,
            Unit::Microsecond => 1,
            _ => 0,
        }
    }

    /// The longest unit of a week or shorter, `self` or below, that divides
    /// both a length and an origin.
    fn dividing(self, length: i64, origin: i64) -> Unit {
        [
            Unit::Date,
            Unit::Hour,
            Unit::Minute,
            Unit::Second,
            Unit::Millisecond,
        ]
        .into_iter()
        .find(|&unit| {
            unit >= self && length % unit.micros() == 0 && origin.rem_euclid(unit.micros()) == 0
        })
        .unwrap_or(Unit::Microsecond)
    }
}

/// Free slice of time: a number of units, counted from an origin.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Slice {
    /// Number of units.
    every: u32,
    /// Unit.
    unit: Unit,
    /// Origin, `None` for the default one.
    origin: Option<Instant>,
}

impl Slice {
    /// Slice of `every` units. `None` for an empty slice, or one longer than the
    /// calendar.
    pub fn new(every: u32, unit: Unit, origin: Option<Instant>) -> Option<Self> {
        let longest = match unit.months() {
            Some(months) => 9999 * 12 / months,
            None => (LAST_DAY - FIRST_DAY + 1) * DAY / unit.micros(),
        };
        (1..=longest).contains(&i64::from(every)).then_some(Slice {
            every,
            unit,
            origin,
        })
    }
}

/// Part of a date, all years together.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Part {
    /// Quarter of the year, 1 to 4.
    Quarter,
    /// Month of the year, 1 to 12.
    Month,
    /// ISO week of its year, 1 to 53.
    Week,
    /// Day of the month, 1 to 31.
    Monthday,
    /// Day of the week, 1 for Monday to 7 for Sunday.
    Weekday,
    /// Hour of the day, 0 to 23.
    Hour,
    /// Minute of the hour, 0 to 59.
    Minute,
    /// Second of the minute, 0 to 59.
    Second,
}

impl Part {
    /// First and last values of the part.
    pub(super) fn range(self) -> (i64, i64) {
        match self {
            Part::Quarter => (1, 4),
            Part::Month => (1, 12),
            Part::Week => (1, 53),
            Part::Monthday => (1, 31),
            Part::Weekday => (1, 7),
            Part::Hour => (0, 23),
            Part::Minute | Part::Second => (0, 59),
        }
    }

    /// Microseconds of the unit the part counts, `None` for a part of the
    /// calendar, which counts days or longer.
    fn unit(self) -> Option<i64> {
        match self {
            Part::Hour => Some(Unit::Hour.micros()),
            Part::Minute => Some(Unit::Minute.micros()),
            Part::Second => Some(Unit::Second.micros()),
            _ => None,
        }
    }

    /// Value of the part of the calendar of a day; 0 for a part of the time.
    fn of_day(self, days: i64) -> i64 {
        match self {
            Part::Quarter => (civil_from_days(days).1 + 2) / 3,
            Part::Month => civil_from_days(days).1,
            Part::Week => iso_week(days).1,
            Part::Monthday => civil_from_days(days).2,
            Part::Weekday => weekday(days),
            _ => 0,
        }
    }

    /// Value of the part of a date, `None` for a part of the time when the time
    /// written is not one of the day.
    fn index(self, date: CellDate) -> Option<i64> {
        match self.unit() {
            Some(unit) => {
                let (_, last) = self.range();
                date.time.map(|time| time / unit % (last + 1))
            }
            None => Some(self.of_day(date.days())),
        }
    }

    /// Values of the part that dates can take, in their order: between two
    /// instants in microseconds from 1970-01-01, the last one excluded, or on
    /// any date; for a part of the calendar, on the days `keeps` accepts. The
    /// week 53, which few years have, only comes from a date of the data.
    fn values(self, within: Option<(i64, i64)>, keeps: impl Fn(i64) -> bool) -> Vec<i64> {
        let (first, last) = self.range();
        let last = if self == Part::Week { 52 } else { last };
        let count = (last - first + 1) as usize;
        let mut found = vec![false; count];
        let mut missing = count;
        // The calendar repeats its days of the week every 28 years.
        let step = self.unit().unwrap_or(DAY);
        let (start, end) = within.unwrap_or_else(|| {
            let start = days_from_civil(2000, 1, 1);
            (start * DAY, (start + 28 * 365 + 7) * DAY)
        });
        let mut position = start.div_euclid(step);
        while missing > 0 && position * step < end {
            let value = match self.unit() {
                Some(_) => position.rem_euclid(last + 1),
                None if keeps(position) => self.of_day(position),
                None => -1,
            };
            if (first..=last).contains(&value) && !found[(value - first) as usize] {
                found[(value - first) as usize] = true;
                missing -= 1;
            }
            position += 1;
        }
        (first..=last)
            .filter(|value| found[(value - first) as usize])
            .collect()
    }
}

/// What a level keeps of the dates, or of the numbers, of its column.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Precision {
    /// A period of the calendar.
    Period(Unit),
    /// A free slice.
    Slice(Slice),
    /// A part of the date, all years together.
    Part(Part),
    /// Classes, for a column of numbers.
    Classes(Classes),
}

/// Scale the slices are counted on.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Scale {
    /// Months from the year 0.
    Months,
    /// Days from 1970-01-01: the time is not read.
    Days,
    /// Microseconds from 1970-01-01.
    Micros,
}

/// Slices of one length.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Slicing {
    /// Scale of the origin and of the length.
    scale: Scale,
    /// Start of the slice 0.
    origin: i64,
    /// Length of a slice.
    length: i64,
    /// Unit whose form names the slices.
    pub name: Unit,
}

impl Slicing {
    /// The slices of a number of units.
    fn of(slice: Slice) -> Self {
        let every = i64::from(slice.every);
        if let Some(own) = slice.unit.months() {
            // Of the origin, only the month counts.
            let origin = slice.origin.map_or(2000 * 12, |from| from.date().months());
            let length = every * own;
            // A slice that does not start with its unit, a half-year from
            // March, is named by its month.
            let aligned = origin % own == 0;
            return Slicing {
                scale: Scale::Months,
                origin,
                length,
                name: if aligned { slice.unit } else { Unit::Month },
            };
        }
        let monday = days_from_civil(2000, 1, 3);
        let Instant { day, time } = slice.origin.unwrap_or(Instant {
            day: monday,
            time: 0,
        });
        let length = every * slice.unit.micros();
        let whole_weeks = time == 0 && (day - monday) % 7 == 0;
        let name = match slice.unit {
            Unit::Week if whole_weeks => Unit::Week,
            Unit::Week => Unit::Date.dividing(length, time),
            unit => unit.dividing(length, time),
        };
        if length % DAY == 0 && time == 0 {
            Slicing {
                scale: Scale::Days,
                origin: day,
                length: length / DAY,
                name,
            }
        } else {
            Slicing {
                scale: Scale::Micros,
                origin: day * DAY + time,
                length,
                name,
            }
        }
    }

    /// Number of the slice of a date; `None` when the slice needs its time, and
    /// the time written is not one of the day.
    fn index(&self, date: CellDate) -> Option<i64> {
        let position = match self.scale {
            Scale::Months => date.months(),
            Scale::Days => date.days(),
            Scale::Micros => date.days() * DAY + date.time?,
        };
        Some((position - self.origin).div_euclid(self.length))
    }

    /// First instant of a slice, in microseconds from 1970-01-01, within the
    /// calendar. The slice ends where the next one starts.
    fn start(&self, index: i64) -> i64 {
        let position = self.origin + index * self.length;
        match self.scale {
            Scale::Months => {
                let months = position.clamp(12, 9999 * 12 + 11);
                days_from_civil(months / 12, months % 12 + 1, 1) * DAY
            }
            Scale::Days => position.clamp(FIRST_DAY, LAST_DAY) * DAY,
            Scale::Micros => position.max(FIRST_DAY * DAY),
        }
    }
}

/// Periods of a precision: numbers them, and names each one.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Periods {
    /// Slices of time, one after the other.
    Slices(Slicing),
    /// Values of a part of the date.
    Part(Part),
    /// Classes of numbers.
    Classes(Classing),
}

impl Precision {
    /// The periods of the precision.
    ///
    /// # Panics
    ///
    /// On classes that the engine has not settled (`Engine::settle`).
    pub(crate) fn periods(self) -> Periods {
        match self {
            Precision::Classes(classes) => {
                Periods::Classes(classes.classing().expect("settled classes"))
            }
            Precision::Period(unit) => Periods::Slices(Slicing::of(Slice {
                every: 1,
                unit,
                origin: None,
            })),
            Precision::Slice(slice) => Periods::Slices(Slicing::of(slice)),
            Precision::Part(part) => Periods::Part(part),
        }
    }
}

/// Period of a date of the same row, on a level above: what a period without a
/// row must agree with.
pub(crate) type Ancestor = (Periods, i64);

impl Periods {
    /// Number of the period of a date, in the order of time: that of a slice,
    /// or the value of a part. `None` when it needs the time, and the time
    /// written is not one of the day, and for classes of numbers.
    pub(super) fn index(&self, date: CellDate) -> Option<i64> {
        match self {
            Periods::Slices(slicing) => slicing.index(date),
            Periods::Part(part) => part.index(date),
            Periods::Classes(_) => None,
        }
    }

    /// Number of the period of an instant.
    pub(crate) fn at(&self, instant: Instant) -> i64 {
        self.index(instant.date()).expect("instant with its time")
    }

    /// First and last periods wanted beyond those of the data: those of the
    /// instants given, or of the bounds that classes carry.
    pub(crate) fn ends(
        &self,
        from: Option<Instant>,
        to: Option<Instant>,
    ) -> (Option<i64>, Option<i64>) {
        match self {
            Periods::Classes(classing) => classing.bounds(),
            _ => (from.map(|from| self.at(from)), to.map(|to| self.at(to))),
        }
    }

    /// Label of a period.
    pub(crate) fn label(&self, index: i64) -> String {
        match self {
            Periods::Slices(slicing) => {
                let start = slicing.start(index);
                labels::of_slice(slicing.name, start.div_euclid(DAY), start.rem_euclid(DAY))
            }
            Periods::Part(part) => labels::of_part(*part, index),
            Periods::Classes(classing) => classing.label(index),
        }
    }

    /// Periods that can come under those of the levels above that read the same
    /// dates: every March under 2026 is 2026-03 alone. `None` when they are more
    /// than `most`.
    ///
    /// # Arguments
    ///
    /// - `range`: first and last slices of the data, which the slices stay in;
    /// - `ancestors`: periods of the levels above, on the same column.
    pub(crate) fn under(
        &self,
        range: (i64, i64),
        ancestors: &[Ancestor],
        most: usize,
    ) -> Option<Vec<i64>> {
        let within = ancestors
            .iter()
            .filter_map(|(periods, index)| match periods {
                Periods::Slices(slicing) => {
                    Some((slicing.start(*index), slicing.start(*index + 1)))
                }
                Periods::Part(_) | Periods::Classes(_) => None,
            })
            .reduce(|a, b| (a.0.max(b.0), a.1.min(b.1)));
        let holds = |day: i64| {
            ancestors.iter().all(|(periods, index)| match periods {
                Periods::Part(part) if part.unit().is_none() => part.of_day(day) == *index,
                _ => true,
            })
        };
        match self {
            Periods::Part(part) => Some(part.values(within, holds)),
            Periods::Classes(classing) => {
                let (first, last) = range;
                let shares = |index: &i64| {
                    ancestors.iter().all(|(periods, over)| match periods {
                        Periods::Classes(above) => classing.meets(*index, above, *over),
                        _ => true,
                    })
                };
                (last - first < most as i64).then(|| (first..=last).filter(shares).collect())
            }
            Periods::Slices(slicing) => {
                let at = |micros: i64| {
                    self.at(Instant {
                        day: micros.div_euclid(DAY),
                        time: micros.rem_euclid(DAY),
                    })
                };
                let (first, last) = match within {
                    Some((start, end)) if start < end => {
                        (range.0.max(at(start)), range.1.min(at(end - 1)))
                    }
                    Some(_) => return Some(Vec::new()),
                    None => range,
                };
                if last - first >= most as i64 {
                    return None;
                }
                // A week can straddle two months: it comes under both.
                let kept = |index: &i64| {
                    let (start, end) = (slicing.start(*index), slicing.start(*index + 1));
                    holds(start.div_euclid(DAY)) || holds((end - 1).div_euclid(DAY))
                };
                Some((first..=last).filter(kept).collect())
            }
        }
    }
}
