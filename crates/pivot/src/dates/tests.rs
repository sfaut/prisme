//! Tests of the dates of a level.

use prisme_store::{Dictionary, Encoder, TextColumn};

use super::calendar::{civil_from_days, days_from_civil, iso_week, weekday};
use super::precision::Periods;
use super::precision::Unit::*;
use super::*;
use crate::Family;

/// Level of cells at a precision.
fn level(cells: &[Option<&str>], unit: Unit) -> DerivedLevel {
    let mut column = TextColumn::default();
    for &cell in cells {
        column.push(cell);
    }
    DerivedLevel::of(&column, &Dictionary::of(&column), Precision::Period(unit))
}

/// Label of each cell at a precision.
fn labels(cells: &[&str], unit: Unit) -> Vec<Option<String>> {
    let cells: Vec<_> = cells.iter().map(|&cell| Some(cell)).collect();
    let level = level(&cells, unit);
    (0..cells.len() as u32)
        .map(|row| level.label(row).map(str::to_owned))
        .collect()
}

/// The label of a single date.
fn single(cell: &str, unit: Unit) -> Option<String> {
    labels(&[cell], unit).remove(0)
}

#[test]
fn a_level_extended_to_appended_rows_is_the_level_of_the_whole_column() {
    let cells = [
        Some("2026-03-01"),
        None,
        Some("2025-12-31"),
        Some("2026-03-15"),
        Some("pas une date"),
        Some("2024-07-01"),
        None,
        Some("2025-12-31"),
    ];
    let mut column = TextColumn::default();
    let mut values = Encoder::default();
    let mut extended: Option<DerivedLevel> = None;
    for block in cells.chunks(3) {
        for &cell in block {
            column.push(cell);
        }
        values.extend(&column, column.len());
        match &mut extended {
            Some(level) => level.extend(&column, values.dictionary()),
            None => {
                extended = Some(DerivedLevel::of(
                    &column,
                    values.dictionary(),
                    Precision::Period(Month),
                ))
            }
        }
    }
    let extended = extended.unwrap();
    let whole = level(&cells, Month);
    assert_eq!(extended.dictionary.codes, whole.dictionary.codes);
    assert_eq!(extended.dictionary.first_rows, whole.dictionary.first_rows);
    assert_eq!(extended.ranks, whole.ranks);
    assert_eq!(extended.labels, whole.labels);
    assert_eq!(extended.longest, whole.longest);
    assert_eq!(extended.outside(), whole.outside());
    assert_eq!(
        extended.listed(),
        [None, Some("2024-07"), Some("2025-12"), Some("2026-03")]
    );
}

#[test]
fn a_date_gives_the_label_of_each_precision() {
    let cell = "2026-05-15 10:30:00";
    assert_eq!(single(cell, Year).unwrap(), "2026");
    assert_eq!(single(cell, Quarter).unwrap(), "2026-T2");
    assert_eq!(single(cell, Month).unwrap(), "2026-05");
    assert_eq!(single(cell, Week).unwrap(), "2026-S20");
    assert_eq!(single(cell, Date).unwrap(), "2026-05-15");
}

#[test]
fn an_instant_gives_the_label_of_each_precision_of_the_time() {
    let cell = "2026-05-15 10:30:15.123456";
    assert_eq!(single(cell, Hour).unwrap(), "2026-05-15 10:00:00");
    assert_eq!(single(cell, Minute).unwrap(), "2026-05-15 10:30:00");
    assert_eq!(single(cell, Second).unwrap(), "2026-05-15 10:30:15");
    assert_eq!(
        single(cell, Millisecond).unwrap(),
        "2026-05-15 10:30:15.123"
    );
    assert_eq!(
        single(cell, Microsecond).unwrap(),
        "2026-05-15 10:30:15.123456"
    );
    assert_eq!(single(cell, Date).unwrap(), "2026-05-15");
}

#[test]
fn a_precision_of_the_time_truncates_and_writes_its_digits() {
    for (cell, precision, expected) in [
        // Truncated, never rounded: the last microsecond of the year stays in it.
        (
            "2026-12-31 23:59:59.999999",
            Millisecond,
            "2026-12-31 23:59:59.999",
        ),
        ("2026-12-31 23:59:59.9", Second, "2026-12-31 23:59:59"),
        ("2026-12-31 23:59:59", Hour, "2026-12-31 23:00:00"),
        // The digits a precision writes, whatever the cell holds.
        (
            "2026-01-15 10:30:15",
            Millisecond,
            "2026-01-15 10:30:15.000",
        ),
        (
            "2026-01-15 10:30:15.5",
            Microsecond,
            "2026-01-15 10:30:15.500000",
        ),
        ("2026-01-15 10:30:15.000000", Second, "2026-01-15 10:30:15"),
        // Beyond the microsecond, as DuckDB's TIMESTAMP_NS.
        (
            "2026-01-15 10:30:15.123456789",
            Microsecond,
            "2026-01-15 10:30:15.123456",
        ),
        // The time as written, its zone left out.
        ("2026-01-15T10:30:15+02:00", Minute, "2026-01-15 10:30:00"),
        ("2026-01-15 00:00:00", Hour, "2026-01-15 00:00:00"),
    ] {
        assert_eq!(
            single(cell, precision).unwrap(),
            expected,
            "{cell} {precision:?}"
        );
    }
}

#[test]
fn instants_group_by_their_unit_in_the_order_of_time() {
    let cells = [
        Some("2026-01-15 10:59:59.999999"),
        Some("2026-01-15 09:00:00"),
        Some("2026-01-15 10:00:00"),
        Some("2025-12-31 23:30:00"),
    ];
    let level = level(&cells, Hour);
    assert_eq!(level.dictionary.codes.to_vec(), [0, 1, 0, 2]);
    assert_eq!(
        level.listed(),
        [
            Some("2025-12-31 23:00:00"),
            Some("2026-01-15 09:00:00"),
            Some("2026-01-15 10:00:00")
        ]
    );
}

#[test]
fn a_date_without_a_time_falls_at_midnight() {
    assert_eq!(single("2026-01-15", Hour).unwrap(), "2026-01-15 00:00:00");
    assert_eq!(
        single("2026-01-15", Microsecond).unwrap(),
        "2026-01-15 00:00:00.000000"
    );
    let cells = [Some("2026-01-15 00:59:59"), Some("2026-01-15")];
    let level = level(&cells, Hour);
    assert_eq!(level.dictionary.codes.to_vec(), [0, 0]);
    assert_eq!(level.first_outside(&[0, 1]), None);
}

#[test]
fn a_time_out_of_the_day_has_no_period_of_the_time() {
    for cell in [
        "2026-01-15 25:00:00",
        "2026-01-15 10:60:00",
        "2026-01-15 10:30",
        "2026-01-15 10:30:15.",
        "2026-01-15 10-30-15",
    ] {
        let cells = [Some("2026-01-15 10:30:00"), Some(cell)];
        let seconds = level(&cells, Second);
        assert_eq!(seconds.first_outside(&[0, 1]), Some(1), "«{cell}»");
        // A precision of the day reads its date.
        assert_eq!(level(&cells, Date).first_outside(&[0, 1]), None, "«{cell}»");
    }
}

#[test]
fn each_month_falls_in_its_quarter() {
    let quarters: Vec<_> = (1..=12)
        .map(|month| single(&format!("2026-{month:02}-01"), Quarter).unwrap())
        .collect();
    assert_eq!(
        quarters,
        [
            "2026-T1", "2026-T1", "2026-T1", "2026-T2", "2026-T2", "2026-T2", "2026-T3", "2026-T3",
            "2026-T3", "2026-T4", "2026-T4", "2026-T4",
        ]
    );
}

#[test]
fn iso_weeks_match_the_iso_calendar() {
    // Values of `date.isocalendar()` in Python.
    for (date, week) in [
        ("2015-12-31", "2015-S53"),
        ("2016-01-03", "2015-S53"),
        ("2018-12-31", "2019-S01"),
        ("2019-12-29", "2019-S52"),
        ("2019-12-30", "2020-S01"),
        ("2020-12-31", "2020-S53"),
        ("2021-01-03", "2020-S53"),
        ("2021-01-04", "2021-S01"),
        ("2024-12-29", "2024-S52"),
        ("2024-12-30", "2025-S01"),
        ("2025-12-28", "2025-S52"),
        ("2025-12-29", "2026-S01"),
        ("2026-01-15", "2026-S03"),
        ("2026-12-31", "2026-S53"),
        ("2027-01-01", "2026-S53"),
        ("2027-01-03", "2026-S53"),
        ("2027-01-04", "2027-S01"),
        ("2000-02-29", "2000-S09"),
        ("1999-01-01", "1998-S53"),
        ("1600-01-01", "1599-S52"),
        ("9999-12-31", "9999-S52"),
    ] {
        assert_eq!(single(date, Week).unwrap(), week, "{date}");
    }
}

#[test]
fn the_year_is_that_of_the_calendar_whatever_its_iso_week() {
    // 2027-01-01 falls in the ISO week 2026-S53, 2025-12-29 in 2026-S01.
    assert_eq!(single("2027-01-01", Year).unwrap(), "2027");
    assert_eq!(single("2027-01-01", Week).unwrap(), "2026-S53");
    assert_eq!(single("2025-12-29", Year).unwrap(), "2025");
    assert_eq!(single("2025-12-29", Week).unwrap(), "2026-S01");
    assert_eq!(single("2026-12-31", Year).unwrap(), "2026");
}

#[test]
fn the_week_changes_on_mondays_only() {
    let mut previous = None;
    for day in days_from_civil(1999, 1, 1)..=days_from_civil(2031, 12, 31) {
        let week = iso_week(day);
        if let Some(previous) = previous {
            assert_eq!(week != previous, weekday(day) == 1, "{day}");
        }
        previous = Some(week);
    }
}

#[test]
fn periods_group_their_rows_and_follow_the_order_of_time() {
    let cells = [
        Some("2026-03-15 08:00:00"),
        Some("2025-12-31"),
        None,
        Some("2026-03-01T23:59:59+02:00"),
        Some("2026-01-15"),
    ];
    let level = level(&cells, Month);
    assert_eq!(level.dictionary.codes.to_vec(), [0, 1, 2, 0, 3]);
    assert_eq!(level.dictionary.first_rows, [0, 1, 2, 4]);
    // NULL, 2025-12, 2026-01, 2026-03.
    assert_eq!(level.ranks, [3, 1, 0, 2]);
    assert_eq!(level.label(3), Some("2026-03"));
    assert_eq!(level.label(2), None);
}

#[test]
fn the_first_and_the_last_year_of_the_calendar_are_read() {
    assert_eq!(single("0001-01-01", Week).unwrap(), "0001-S01");
    assert_eq!(single("9999-12-31", Month).unwrap(), "9999-12");
}

#[test]
fn a_cell_outside_of_the_calendar_gives_its_row() {
    for cell in [
        "0000-00-00",
        "2026-03-00",
        "2026-00-15",
        "2026-02-30",
        "2025-02-29",
        "0000-01-01",
        "12345-06-07",
        "infinity",
        "Nord",
        "",
        "2026",
        "2026-01",
        "26-01-15",
        "2026-1-15",
        "2026-13-01",
        "2026-01-32",
        "2026-01-15x",
        "2026-01-15 BC",
        "0044-03-15 12:00:00 BC",
        "0001-01-01 (BC)",
        "-2026-01-15",
        "+026-01-15",
        "99999999999-01-15",
    ] {
        for precision in [Year, Quarter, Month, Week, Date, Hour, Microsecond] {
            let cells = [Some("2026-01-15 10:30:00"), None, Some(cell)];
            let level = level(&cells, precision);
            assert_eq!(level.first_outside(&[0, 1, 2]), Some(2), "«{cell}»");
        }
    }
}

#[test]
fn only_the_rows_given_can_be_outside_of_the_calendar() {
    let cells = [Some("0000-00-00"), Some("2026-01-15"), Some("2026-03-00")];
    let level = level(&cells, Month);
    assert_eq!(level.first_outside(&[1]), None);
    assert_eq!(level.first_outside(&[1, 2, 0]), Some(2));
}

#[test]
fn a_cell_outside_of_the_calendar_groups_apart_from_null() {
    let cells = [Some("2026-01-15"), Some("0000-00-00"), None, Some("x")];
    let level = level(&cells, Month);
    assert_eq!(level.dictionary.codes.to_vec(), [0, 1, 2, 1]);
    // NULL, outside of the calendar, 2026-01.
    assert_eq!(level.ranks, [2, 1, 0]);
}

#[test]
fn the_periods_are_listed_in_the_order_of_time_without_the_cells_outside() {
    let cells = [
        Some("2026-03-15"),
        Some("0000-00-00"),
        None,
        Some("2026-01-15"),
    ];
    assert_eq!(
        level(&cells, Month).listed(),
        [None, Some("2026-01"), Some("2026-03")]
    );
}

#[test]
fn a_date_an_instant_or_an_hour_compares_in_its_form() {
    for (family, cell, expected) in [
        (Family::Date, "2026-01-15", Some("2026-01-15")),
        (Family::Date, "0000-00-00", None),
        (Family::Date, "2026-02-30", None),
        (Family::Date, "2026-01-15 10:00:00", None),
        (Family::Date, "infinity", None),
        (
            Family::Datetime,
            "2026-01-15 10:30:00",
            Some("2026-01-15 10:30:00"),
        ),
        (
            Family::Datetime,
            "2026-01-15 10:30:00.500",
            Some("2026-01-15 10:30:00.5"),
        ),
        (
            Family::Datetime,
            "2026-01-15 10:30:00.000",
            Some("2026-01-15 10:30:00"),
        ),
        (Family::Datetime, "2026-01-15", None),
        (Family::Datetime, "0000-00-00 00:00:00", None),
        (Family::Datetime, "2026-01-15T10:30:00", None),
        (Family::Datetime, "2026-01-15 10:30:00+01", None),
        (Family::Time, "10:30:00", Some("10:30:00")),
        (Family::Time, "10:30:00.10", Some("10:30:00.1")),
        (Family::Time, "00:00:00", Some("00:00:00")),
        (Family::Time, "23:59:59", Some("23:59:59")),
        (Family::Time, "25:00:00", None),
        (Family::Time, "-12:00:00", None),
        (Family::Time, "100:00:00", None),
        (Family::Time, "10:60:00", None),
        (Family::Time, "10:30", None),
        (Family::Time, "10:30:00.", None),
        (Family::Time, "10:30:00.x", None),
    ] {
        assert_eq!(comparable(family, cell), expected, "{family:?} «{cell}»");
    }
}

#[test]
fn a_label_has_the_form_of_its_precision() {
    for (precision, text, expected) in [
        (Year, "2026", true),
        (Year, "0000", false),
        (Year, "2026-01", false),
        (Year, "26", false),
        (Quarter, "2026-T1", true),
        (Quarter, "2026-T5", false),
        (Quarter, "2026-1", false),
        (Month, "2026-12", true),
        (Month, "2026-13", false),
        (Month, "2026-1", false),
        (Week, "2026-S53", true),
        (Week, "2026-S54", false),
        (Week, "2026-S00", false),
        (Week, "2026-03", false),
        (Date, "2026-01-15", true),
        (Date, "2026-02-30", false),
        (Date, "2026-01-15 10:00:00", false),
        (Hour, "2026-01-15 10:00:00", true),
        (Hour, "2026-01-15 10:30:00", false),
        (Hour, "2026-01-15 24:00:00", false),
        (Hour, "2026-01-15 10", false),
        (Hour, "2026-02-30 10:00:00", false),
        (Minute, "2026-01-15 10:30:00", true),
        (Minute, "2026-01-15 10:30:15", false),
        (Second, "2026-01-15 10:30:15", true),
        (Second, "2026-01-15 10:30:15.000", false),
        (Second, "2026-01-15T10:30:15", false),
        (Millisecond, "2026-01-15 10:30:15.123", true),
        (Millisecond, "2026-01-15 10:30:15.12", false),
        (Millisecond, "2026-01-15 10:30:15.1234", false),
        (Millisecond, "2026-01-15 10:30:15", false),
        (Millisecond, "2026-01-15 10:30:15.1.3", false),
        (Microsecond, "2026-01-15 10:30:15.123456", true),
        (Microsecond, "2026-01-15 10:30:15.123", false),
        (Microsecond, "2026-01-15 10:30:15.12345x", false),
    ] {
        assert_eq!(
            is_label(Precision::Period(precision), text),
            expected,
            "{precision:?} «{text}»"
        );
    }
}

#[test]
fn a_column_of_dates_of_the_calendar_has_no_cell_outside() {
    let cells = [Some("2026-01-15"), None];
    assert_eq!(level(&cells, Month).first_outside(&[0, 1]), None);
}

/// Label of a date at a precision that is not a period.
fn named(cell: &str, precision: Precision) -> String {
    let date = calendar::CellDate::parse(cell).expect("date of the calendar");
    let periods = precision.periods();
    periods.label(periods.index(date).expect("time of the day"))
}

/// Free slice of the default origin, or of another one.
fn slice(every: u32, unit: Unit, origin: Option<&str>) -> Precision {
    let origin = origin.map(|text| Instant::parse(text).expect("origin"));
    Precision::Slice(Slice::new(every, unit, origin).expect("slice"))
}

/// Periods a precision offers under those of the levels above, by their labels.
fn offered(precision: Precision, range: (&str, &str), above: &[(Precision, &str)]) -> Vec<String> {
    let periods = precision.periods();
    let at = |periods: Periods, text| periods.at(Instant::parse(text).expect("instant"));
    let ancestors: Vec<Ancestor> = above
        .iter()
        .map(|&(precision, text)| (precision.periods(), at(precision.periods(), text)))
        .collect();
    periods
        .under(
            (at(periods, range.0), at(periods, range.1)),
            &ancestors,
            1000,
        )
        .expect("few periods")
        .into_iter()
        .map(|index| periods.label(index))
        .collect()
}

#[test]
fn the_days_and_the_dates_of_the_calendar_match() {
    for day in (days_from_civil(1, 1, 1)..=days_from_civil(9999, 12, 31)).step_by(97) {
        let (year, month, monthday) = civil_from_days(day);
        assert_eq!(days_from_civil(year, month, monthday), day);
    }
    assert_eq!(civil_from_days(0), (1970, 1, 1));
}

#[test]
fn the_long_periods_have_their_label() {
    for (cell, century, decade, half) in [
        ("2026-06-30", "20XX", "202X", "2026-H1"),
        ("2000-07-01", "20XX", "200X", "2000-H2"),
        ("1999-12-31", "19XX", "199X", "1999-H2"),
        ("0001-01-01", "00XX", "000X", "0001-H1"),
        ("9999-12-31", "99XX", "999X", "9999-H2"),
    ] {
        assert_eq!(single(cell, Century).unwrap(), century);
        assert_eq!(single(cell, Decade).unwrap(), decade);
        assert_eq!(single(cell, Half).unwrap(), half);
    }
}

#[test]
fn a_free_slice_is_named_after_its_start() {
    for (cell, precision, expected) in [
        (
            "2026-01-15 10:44:59",
            slice(15, Minute, None),
            "2026-01-15 10:30:00",
        ),
        (
            "2026-01-15 10:44:59",
            slice(90, Minute, None),
            "2026-01-15 10:30:00",
        ),
        (
            "2026-01-15 10:44:59",
            slice(120, Minute, None),
            "2026-01-15 10:00:00",
        ),
        (
            "2026-01-15 10:44:59",
            slice(24, Hour, None),
            "2026-01-15 00:00:00",
        ),
        (
            "2026-01-15 10:44:59.5",
            slice(500, Millisecond, None),
            "2026-01-15 10:44:59.500",
        ),
        ("2026-01-15", slice(5, Year, None), "2025"),
        ("2026-01-15", slice(2, Quarter, None), "2026-T1"),
        // 1,358 weeks after 2000-01-03, a Monday.
        ("2026-01-15", slice(2, Week, None), "2026-S03"),
        (
            "2026-01-15",
            slice(1, Week, Some("2026-01-04")),
            "2026-01-11",
        ),
        ("2026-01-15", slice(1, Half, Some("2025-03-01")), "2025-09"),
        (
            "2026-01-15 05:00:00",
            slice(1, Date, Some("2026-01-01 06:00:00")),
            "2026-01-14 06:00:00",
        ),
        ("0001-01-02", slice(5, Year, None), "0001"),
    ] {
        assert_eq!(named(cell, precision), expected, "{cell} {precision:?}");
    }
}

#[test]
fn a_slice_is_neither_empty_nor_longer_than_the_calendar() {
    assert!(Slice::new(0, Minute, None).is_none());
    assert!(Slice::new(99, Century, None).is_some());
    assert!(Slice::new(100, Century, None).is_none());
    assert!(Slice::new(u32::MAX, Week, None).is_none());
    assert!(Slice::new(u32::MAX, Microsecond, None).is_some());
}

#[test]
fn a_part_leaves_out_the_year() {
    let cell = "2026-12-31 09:05:07";
    for (part, expected) in [
        (Part::Quarter, "4"),
        (Part::Month, "12"),
        (Part::Week, "53"),
        (Part::Monthday, "31"),
        (Part::Weekday, "4"),
        (Part::Hour, "09"),
        (Part::Minute, "05"),
        (Part::Second, "07"),
    ] {
        assert_eq!(named(cell, Precision::Part(part)), expected, "{part:?}");
    }
}

#[test]
fn a_label_of_a_slice_or_of_a_part_has_its_form() {
    for (precision, text, expected) in [
        (Precision::Period(Century), "20XX", true),
        (Precision::Period(Century), "2000", false),
        (Precision::Period(Decade), "202X", true),
        (Precision::Period(Decade), "20XX", false),
        (Precision::Period(Half), "2026-H2", true),
        (Precision::Period(Half), "2026-H3", false),
        (slice(15, Minute, None), "2026-01-15 10:30:00", true),
        (slice(15, Minute, None), "2026-01-15", false),
        (slice(24, Hour, None), "2026-01-15 00:00:00", true),
        (Precision::Part(Part::Month), "03", true),
        (Precision::Part(Part::Month), "3", false),
        (Precision::Part(Part::Month), "13", false),
        (Precision::Part(Part::Weekday), "7", true),
        (Precision::Part(Part::Hour), "00", true),
    ] {
        assert_eq!(
            is_label(precision, text),
            expected,
            "{precision:?} «{text}»"
        );
    }
}

#[test]
fn the_periods_between_two_dates_follow_each_other() {
    let months = offered(Precision::Period(Month), ("2025-11-30", "2026-02-01"), &[]);
    assert_eq!(months, ["2025-11", "2025-12", "2026-01", "2026-02"]);
    let weekdays = offered(
        Precision::Part(Part::Weekday),
        ("2026-01-15", "2026-01-15"),
        &[],
    );
    assert_eq!(weekdays, ["1", "2", "3", "4", "5", "6", "7"]);
    let weeks = offered(
        Precision::Part(Part::Week),
        ("2026-01-15", "2026-01-15"),
        &[],
    );
    assert_eq!(weeks.len(), 52);
}

#[test]
fn the_periods_agree_with_those_of_the_levels_above() {
    let range = ("2025-01-01", "2027-12-31");
    let month = Precision::Period(Month);
    let quarter = (Precision::Period(Quarter), "2026-05-01");
    assert_eq!(
        offered(month, range, &[quarter]),
        ["2026-04", "2026-05", "2026-06"]
    );
    let march = (Precision::Part(Part::Month), "2026-03-01");
    assert_eq!(
        offered(month, range, &[march]),
        ["2025-03", "2026-03", "2027-03"]
    );
    // The week 2026-S14, from March 30 to April 5, comes under both months.
    for monthly in ["2026-03-01", "2026-04-01"] {
        let weeks = offered(Precision::Period(Week), range, &[(month, monthly)]);
        assert!(weeks.contains(&"2026-S14".to_owned()), "{monthly}");
    }
    let days = offered(
        Precision::Part(Part::Monthday),
        range,
        &[(month, "2026-02-01")],
    );
    assert_eq!(days.len(), 28);
    let february = (Precision::Part(Part::Month), "2026-02-01");
    assert_eq!(
        offered(Precision::Part(Part::Monthday), range, &[february]).len(),
        29
    );
    let months = offered(Precision::Part(Part::Month), range, &[quarter]);
    assert_eq!(months, ["04", "05", "06"]);
    let hours = offered(
        Precision::Part(Part::Hour),
        range,
        &[(slice(12, Hour, None), "2026-01-15 13:00:00")],
    );
    assert_eq!(hours.first().map(String::as_str), Some("12"));
    assert_eq!(hours.len(), 12);
}

#[test]
fn too_many_periods_are_not_listed() {
    let periods = Precision::Period(Microsecond).periods();
    assert_eq!(periods.under((0, i64::MAX / 2), &[], 1000), None);
}
