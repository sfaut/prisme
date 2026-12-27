//! Labels of the periods, written so that the order of the texts is that of
//! time: a period after its start (`2026-T2`, `2026-S20`, `2026-01-15 10:00:00`),
//! a part of a date by its number, on as many digits as its largest value
//! (`03`).

use super::calendar::{CellDate, civil_from_days, digits, iso_week, time_of_day};
use super::precision::{Part, Periods, Precision, Unit};

/// Digits of the fraction of the seconds the labels of a unit write.
fn fraction_digits(unit: Unit) -> usize {
    match unit {
        Unit::Millisecond => 3,
        Unit::Microsecond => 6,
        _ => 0,
    }
}

/// Label of a slice, in the form of a unit, after its first instant.
///
/// # Arguments
///
/// - `unit`: unit whose form names the slice;
/// - `day`: its first day, in days from 1970-01-01;
/// - `time`: microseconds in that day.
pub(super) fn of_slice(unit: Unit, day: i64, time: i64) -> String {
    let (year, month, monthday) = civil_from_days(day);
    match unit {
        Unit::Century => format!("{:02}XX", year / 100),
        Unit::Decade => format!("{:03}X", year / 10),
        Unit::Year => format!("{year:04}"),
        Unit::Half => format!("{year:04}-H{}", (month + 5) / 6),
        Unit::Quarter => format!("{year:04}-T{}", (month + 2) / 3),
        Unit::Month => format!("{year:04}-{month:02}"),
        Unit::Week => {
            let (year, week) = iso_week(day);
            format!("{year:04}-S{week:02}")
        }
        Unit::Date => format!("{year:04}-{month:02}-{monthday:02}"),
        _ => {
            let seconds = time / 1_000_000;
            let clock = format!(
                "{year:04}-{month:02}-{monthday:02} {:02}:{:02}:{:02}",
                seconds / 3600,
                seconds / 60 % 60,
                seconds % 60
            );
            match fraction_digits(unit) {
                0 => clock,
                digits => {
                    let fraction = time % 1_000_000 / 10_i64.pow(6 - digits as u32);
                    format!("{clock}.{fraction:0digits$}")
                }
            }
        }
    }
}

/// Digits of the labels of a part.
fn part_digits(part: Part) -> usize {
    match part {
        Part::Quarter | Part::Weekday => 1,
        _ => 2,
    }
}

/// Label of a value of a part.
pub(super) fn of_part(part: Part, value: i64) -> String {
    let digits = part_digits(part);
    format!("{value:0digits$}")
}

/// Is a text a label a precision can give? A period that does not hold a date of
/// a column, such as a week 53 of a year of 52 weeks, is one: it keeps nothing.
pub(crate) fn is_label(precision: Precision, text: &str) -> bool {
    match precision.periods() {
        Periods::Slices(slicing) => names_slice(slicing.name, text),
        Periods::Part(part) => {
            let (first, last) = part.range();
            in_range(Some(text), part_digits(part), first, last)
        }
        // The order of these texts is not that of the numbers: a filter compares
        // the numbers of the column instead.
        Periods::Classes(_) => false,
    }
}

/// Is a field a number of `length` digits, between `first` and `last`?
fn in_range(field: Option<&str>, length: usize, first: i64, last: i64) -> bool {
    field
        .filter(|field| field.len() == length)
        .and_then(digits)
        .is_some_and(|value| (first..=last).contains(&value))
}

/// Is a text a label in the form of a unit?
fn names_slice(unit: Unit, text: &str) -> bool {
    match unit {
        Unit::Century => return in_range(text.strip_suffix("XX"), 2, 0, 99),
        Unit::Decade => return in_range(text.strip_suffix('X'), 3, 0, 999),
        _ => {}
    }
    let (Some(year), Some(rest)) = (text.get(..4), text.get(4..)) else {
        return false;
    };
    in_range(Some(year), 4, 1, 9999)
        && match unit {
            Unit::Year => rest.is_empty(),
            Unit::Half => in_range(rest.strip_prefix("-H"), 1, 1, 2),
            Unit::Quarter => in_range(rest.strip_prefix("-T"), 1, 1, 4),
            Unit::Month => in_range(rest.strip_prefix('-'), 2, 1, 12),
            Unit::Week => in_range(rest.strip_prefix("-S"), 2, 1, 53),
            Unit::Date => text.len() == 10 && CellDate::parse(text).is_some(),
            _ => names_instant(unit, text),
        }
}

/// Is a text the label of an instant to a unit of the time: a day of the
/// calendar, a space, `HH:MM:SS` with the fields below the unit at 0, then the
/// digits of the fraction the unit writes?
fn names_instant(unit: Unit, text: &str) -> bool {
    let Some(time) = text.get(11..) else {
        return false;
    };
    let written = match fraction_digits(unit) {
        0 => time.len() == 8,
        digits => {
            time.len() == 9 + digits
                && time.as_bytes()[8] == b'.'
                && time.bytes().skip(9).all(|byte| byte.is_ascii_digit())
        }
    };
    text.get(..10)
        .is_some_and(|date| CellDate::parse(date).is_some())
        && text.as_bytes()[10] == b' '
        && written
        && time_of_day(time).is_some_and(|time| time % unit.micros() == 0)
}
