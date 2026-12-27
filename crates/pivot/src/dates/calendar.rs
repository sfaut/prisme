//! Dates read in the text of a cell, by the civil calendar of the years 0001 to
//! 9999, and the days they fall on.

use crate::Family;

/// Microseconds of a day.
pub(super) const DAY: i64 = 86_400_000_000;

/// First and last days of the calendar: 0001-01-01 and 9999-12-31.
pub(super) const FIRST_DAY: i64 = days_from_civil(1, 1, 1);
pub(super) const LAST_DAY: i64 = days_from_civil(9999, 12, 31);

/// Number written by a field of digits.
pub(super) fn digits(field: &str) -> Option<i64> {
    if field.bytes().all(|byte| byte.is_ascii_digit()) {
        field.parse::<i32>().ok().map(i64::from)
    } else {
        None
    }
}

/// Days from 1970-01-01 to a day of the civil calendar, proleptic Gregorian
/// (`days_from_civil`, by Howard Hinnant).
pub(super) const fn days_from_civil(year: i64, month: i64, day: i64) -> i64 {
    let year = if month <= 2 { year - 1 } else { year };
    let year_of_era = year.rem_euclid(400);
    let shifted_month = if month > 2 { month - 3 } else { month + 9 };
    let day_of_year = (153 * shifted_month + 2) / 5 + day - 1;
    let day_of_era = year_of_era * 365 + year_of_era / 4 - year_of_era / 100 + day_of_year;
    year.div_euclid(400) * 146_097 + day_of_era - 719_468
}

/// Day of the civil calendar at a number of days from 1970-01-01
/// (`civil_from_days`, by Howard Hinnant): its year, its month and its day.
pub(super) fn civil_from_days(days: i64) -> (i64, i64, i64) {
    let shifted = days + 719_468;
    let day_of_era = shifted.rem_euclid(146_097);
    let year_of_era =
        (day_of_era - day_of_era / 1460 + day_of_era / 36_524 - day_of_era / 146_096) / 365;
    let day_of_year = day_of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
    let shifted_month = (5 * day_of_year + 2) / 153;
    let day = day_of_year - (153 * shifted_month + 2) / 5 + 1;
    let month = if shifted_month < 10 {
        shifted_month + 3
    } else {
        shifted_month - 9
    };
    let year = year_of_era + shifted.div_euclid(146_097) * 400 + i64::from(month <= 2);
    (year, month, day)
}

/// Number of days of a month.
fn days_in_month(year: i64, month: i64) -> i64 {
    let (next_year, next_month) = if month == 12 {
        (year + 1, 1)
    } else {
        (year, month + 1)
    };
    days_from_civil(next_year, next_month, 1) - days_from_civil(year, month, 1)
}

/// Day of the week of a day: 1 for Monday, 7 for Sunday.
pub(super) fn weekday(days: i64) -> i64 {
    // 1970-01-01 was a Thursday.
    (days + 3).rem_euclid(7) + 1
}

/// ISO year and ISO week of a day: a week starts on Monday, and belongs to the
/// year of its Thursday.
pub(super) fn iso_week(days: i64) -> (i64, i64) {
    let thursday = days - weekday(days) + 4;
    let (year, _, _) = civil_from_days(thursday);
    (year, (thursday - days_from_civil(year, 1, 1)) / 7 + 1)
}

/// Microseconds in the day of a time written `HH:MM:SS`, then an optional
/// fraction, then anything, such as a time zone: the fraction is truncated to
/// the microsecond. `None` without such a time, or for an hour out of the day.
pub(super) fn time_of_day(text: &str) -> Option<i64> {
    let field = |range: std::ops::Range<usize>, largest: i64| {
        text.get(range)
            .and_then(digits)
            .filter(|&value| value <= largest)
    };
    let separated = text.get(2..3) == Some(":") && text.get(5..6) == Some(":");
    let (hour, minute, second) = (field(0..2, 23)?, field(3..5, 59)?, field(6..8, 59)?);
    if !separated {
        return None;
    }
    let fraction = match text[8..].strip_prefix('.') {
        Some(rest) => {
            let digits_end = rest
                .find(|character: char| !character.is_ascii_digit())
                .unwrap_or(rest.len());
            if digits_end == 0 {
                return None;
            }
            let kept = &rest[..digits_end.min(6)];
            digits(kept)? * 10_i64.pow(6 - kept.len() as u32)
        }
        None => 0,
    };
    Some(((hour * 60 + minute) * 60 + second) * 1_000_000 + fraction)
}

/// Date of the calendar written in a cell, with its time when one follows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct CellDate {
    /// Year.
    pub(super) year: i64,
    /// Month.
    pub(super) month: i64,
    /// Day of the month.
    pub(super) day: i64,
    /// Microseconds in the day: 0, midnight, for a date written without a time;
    /// `None` for a time that is not one of the day.
    pub(super) time: Option<i64>,
}

impl CellDate {
    /// Reads the date at the start of a cell: `YYYY-MM-DD`, then nothing or a
    /// time. `None` for any other text, and for a date outside of the calendar.
    pub(super) fn parse(cell: &str) -> Option<Self> {
        let (year, rest) = cell.split_once('-')?;
        let (month, rest) = rest.split_once('-')?;
        let day = rest.get(..2)?;
        let time = &rest[2..];
        let time_follows =
            time.is_empty() || matches!(time.as_bytes(), [b' ' | b'T', b'0'..=b'9', ..]);
        if year.len() < 4 || month.len() != 2 || !time_follows || time.ends_with("BC") {
            return None;
        }
        let (year, month, day) = (digits(year)?, digits(month)?, digits(day)?);
        let in_calendar = (1..=9999).contains(&year)
            && (1..=12).contains(&month)
            && (1..=days_in_month(year, month)).contains(&day);
        let time = match time.get(1..) {
            Some(written) => time_of_day(written),
            None => Some(0),
        };
        in_calendar.then_some(CellDate {
            year,
            month,
            day,
            time,
        })
    }

    /// Days from 1970-01-01.
    pub(super) fn days(self) -> i64 {
        days_from_civil(self.year, self.month, self.day)
    }

    /// Months from the year 0.
    pub(super) fn months(self) -> i64 {
        self.year * 12 + self.month - 1
    }
}

/// Instant of the calendar: a bound of the periods of a level, or the origin of
/// its slices.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Instant {
    /// Days from 1970-01-01.
    pub(super) day: i64,
    /// Microseconds in the day.
    pub(super) time: i64,
}

impl Instant {
    /// Reads an instant written as a cell is: a day, midnight, or a day and a
    /// time, whose zone is left out. `None` for any other text.
    pub fn parse(text: &str) -> Option<Self> {
        let date = CellDate::parse(text)?;
        Some(Instant {
            day: date.days(),
            time: date.time?,
        })
    }

    /// The instant as a cell gives it.
    pub(super) fn date(self) -> CellDate {
        let (year, month, day) = civil_from_days(self.day);
        CellDate {
            year,
            month,
            day,
            time: Some(self.time),
        }
    }
}

/// Is a text an hour of the day, `HH:MM:SS` with an optional fraction? MySQL and
/// MariaDB can hold others, such as `25:00:00` or `-120:00:00`.
fn is_time(text: &str) -> bool {
    let (clock, fraction) = match text.split_once('.') {
        Some((clock, fraction)) => (clock, Some(fraction)),
        None => (text, None),
    };
    let mut fields = clock.split(':');
    let mut field = |largest: i64| {
        fields
            .next()
            .filter(|field| field.len() == 2)
            .and_then(digits)
            .is_some_and(|value| value <= largest)
    };
    field(23)
        && field(59)
        && field(59)
        && clock.len() == 8
        && fraction.is_none_or(|digits| {
            !digits.is_empty() && digits.bytes().all(|byte| byte.is_ascii_digit())
        })
}

/// Text of a date, an instant or an hour that compares in the order of time: the
/// cell without the zeros that end its fraction, so that `10:30:00.50` equals
/// `10:30:00.5`. `None` for a text outside of the calendar or of the day.
pub(crate) fn comparable(family: Family, cell: &str) -> Option<&str> {
    let date = |text: &str| text.len() == 10 && CellDate::parse(text).is_some();
    let valid = match family {
        Family::Date => date(cell),
        Family::Datetime => {
            date(cell.get(..10)?) && cell.get(10..11)? == " " && cell.get(11..).is_some_and(is_time)
        }
        Family::Time => is_time(cell),
        _ => true,
    };
    valid.then(|| {
        if family != Family::Date && cell.contains('.') {
            cell.trim_end_matches('0').trim_end_matches('.')
        } else {
            cell
        }
    })
}
