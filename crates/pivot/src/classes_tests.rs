//! Tests of the classes of numbers (`classes`), on tables.

use super::tests::flat;
use super::*;

/// Ages, countries and scores: no age between 20 and 30.
const ROWS: [[Option<&str>; 3]; 6] = [
    [Some("12"), Some("France"), Some("0.1")],
    [Some("20"), Some("Spain"), Some("0.3")],
    [Some("35"), Some("France"), Some("0.25")],
    [Some("39"), Some("France"), Some("0.9")],
    [Some("61"), Some("Spain"), Some("0.3")],
    [None, Some("Spain"), Some("0.5")],
];

/// Engine of some rows of an age, a country and a score.
fn engine(rows: &[[Option<&str>; 3]]) -> Engine {
    let mut store = Store::new(3);
    for row in rows {
        store.push_row(row);
    }
    Engine::new(store, vec![Family::Exact, Family::Other, Family::Float])
}

/// Number of a text.
fn number(text: &str) -> Decimal {
    Decimal::parse(text).expect("number")
}

/// Level of a column by classes of a width.
fn by_width(column: usize, width: &str, min: Option<&str>, max: Option<&str>) -> Level {
    let classes = Classes::by_width(number(width), min.map(number), max.map(number));
    level(column, classes)
}

/// Level of a column by a number of classes.
fn by_count(column: usize, count: u32) -> Level {
    level(column, Classes::by_count(count, None, None))
}

/// Level of a column by some classes.
fn level(column: usize, classes: Option<Classes>) -> Level {
    Level {
        column,
        precision: classes.map(Precision::Classes),
    }
}

/// Numbers of rows by some levels, the classes without a row shown if asked.
fn counts(rows: Vec<Level>, filled: bool) -> Request {
    Request {
        fill_rows: rows.iter().map(|_| filled.then(Filling::default)).collect(),
        rows,
        measures: vec![Measure::CountStar],
        ..Request::default()
    }
}

/// Table of a request as text, one line per line.
fn text(engine: &Engine, request: &Request) -> String {
    let table = engine.compute(request).expect("table");
    flat(engine, &table, &["level", "under"], &["rows"])
}

/// Labels of the first level of a request, in order.
fn labels(engine: &Engine, request: &Request) -> Vec<String> {
    let text = text(engine, request);
    text.lines()
        .filter(|line| !line.is_empty())
        .map(|line| line.trim().to_owned())
        .collect()
}

#[test]
fn groups_the_numbers_by_class_and_adds_those_without_a_row() {
    let engine = engine(&ROWS);
    let request = counts(vec![by_width(0, "10", None, None)], true);
    let found = labels(&engine, &request).join("\n");
    for expected in [
        "10 – 20",
        "20 – 30",
        "30 – 40",
        "40 – 50",
        "50 – 60",
        "60 – 70",
    ] {
        assert!(found.contains(expected), "{found}");
    }
    let places: Vec<_> = ["10 – 20", "20 – 30", "40 – 50", "60 – 70"]
        .iter()
        .map(|label| found.find(label))
        .collect();
    assert!(places.is_sorted(), "{found}");
    let request = counts(vec![by_width(0, "10", None, None)], false);
    assert!(!labels(&engine, &request).join("\n").contains("40 – 50"));
}

#[test]
fn keeps_the_rows_out_of_the_bounds_in_groups_of_their_own() {
    let engine = engine(&ROWS);
    let request = counts(vec![by_width(0, "10", Some("20"), Some("50"))], true);
    let found = labels(&engine, &request).join("\n");
    let order = ["< 20", "20 – 30", "30 – 40", "40 – 50", "> 50"];
    let places: Vec<_> = order.iter().map(|label| found.find(label)).collect();
    assert!(places.iter().all(Option::is_some), "{found}");
    assert!(places.is_sorted(), "{found}");
}

#[test]
fn a_number_of_classes_reads_the_rows_the_grid_keeps() {
    let mut engine = engine(&ROWS);
    let request = counts(vec![by_count(0, 5)], false);
    assert!(labels(&engine, &request).join("\n").contains("60 – 80"));
    engine.set_kept(Some(vec![0, 1])).unwrap();
    let found = labels(&engine, &request).join("\n");
    assert!(
        found.contains("12 – 14") && found.contains("20 – 22"),
        "{found}"
    );
    assert_eq!(
        engine.distinct_at(by_count(2, 2)).unwrap().last(),
        Some(&Some("0.8 – 1"))
    );
}

#[test]
fn a_narrower_class_comes_under_the_wider_one_that_holds_it() {
    let engine = engine(&ROWS);
    let levels = vec![by_width(0, "50", None, None), by_width(0, "25", None, None)];
    let found = labels(&engine, &counts(levels, true)).join("\n");
    assert_eq!(found.matches("25 – 50").count(), 1, "{found}");
    assert_eq!(found.matches("75 – 100").count(), 0, "{found}");
}

#[test]
fn an_update_follows_the_rows_received() {
    let mut growing = engine(&ROWS[..2]);
    let request = counts(vec![by_count(0, 5)], true);
    growing.update(&request).unwrap();
    for row in &ROWS[2..] {
        growing.store_mut().push_row(row);
    }
    growing.grow();
    let table = growing.update(&request).unwrap();
    let found = flat(&growing, &table, &["level"], &["rows"]);
    let whole = engine(&ROWS);
    let expected = flat(
        &whole,
        &whole.compute(&request).unwrap(),
        &["level"],
        &["rows"],
    );
    assert_eq!(found, expected);
}

#[test]
fn refuses_classes_of_texts_and_numbers_that_have_none() {
    let refused = |rows: &[[Option<&str>; 3]], level: Level| {
        engine(rows).compute(&counts(vec![level], false)).err()
    };
    assert_eq!(
        refused(&ROWS, by_count(1, 5)),
        Some(Error::ClassesNotNumeric { column: 1 })
    );
    let row = [[Some("1"), None, Some("NaN")]];
    assert_eq!(
        refused(&row, by_width(2, "1", None, None)),
        Some(Error::Number {
            column: 2,
            error: NumberError::Invalid { row: 0 }
        })
    );
    let row = [[Some("1"), None, Some("1e300")]];
    assert_eq!(
        refused(&row, by_count(2, 5)),
        Some(Error::Classes { column: 2 })
    );
}
