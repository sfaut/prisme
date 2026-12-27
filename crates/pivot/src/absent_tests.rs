//! Tests of the periods without a row (`absent`), on tables.

use super::tests::flat;
use super::*;

/// Dates, countries and amounts: nothing in February, nor in Spain in March.
const ROWS: [[&str; 3]; 4] = [
    ["2026-01-05", "France", "10.50"],
    ["2026-01-20", "Spain", "4"],
    ["2026-03-02", "France", "7"],
    ["2026-04-30", "Spain", "2"],
];

/// Engine of some rows of a date, a country and an amount.
fn engine(rows: &[[&str; 3]]) -> Engine {
    let mut store = Store::new(3);
    for row in rows {
        store.push_row(&row.map(Some));
    }
    Engine::new(store, vec![Family::Date, Family::Other, Family::Exact])
}

/// Level of the dates at a precision.
fn dated(precision: Precision) -> Level {
    Level {
        column: 0,
        precision: Some(precision),
    }
}

/// Level of the dates by a unit.
fn by(unit: Unit) -> Level {
    dated(Precision::Period(unit))
}

/// Periods without a row, with a value.
fn filling(value: EmptyValue) -> Option<Filling> {
    Some(Filling {
        value,
        ..Filling::default()
    })
}

/// Amounts by month, with the periods without a row.
fn monthly(value: EmptyValue, measures: Vec<Measure>) -> Request {
    Request {
        rows: vec![by(Unit::Month)],
        measures,
        fill_rows: vec![filling(value)],
        ..Request::default()
    }
}

/// Table as text, one line per line.
fn text(engine: &Engine, table: &Table, levels: &[&str]) -> String {
    let measures = ["a", "b", "c", "d", "e"];
    flat(engine, table, levels, &measures)
}

#[test]
fn a_period_without_a_row_shows_the_value_of_each_measure_on_no_row() {
    let engine = engine(&ROWS);
    let measures = vec![
        Measure::CountStar,
        Measure::Sum(2),
        Measure::Avg(2),
        Measure::Min(2.into()),
        Measure::CountDistinct(1.into()),
    ];
    let request = monthly(EmptyValue::Measure, measures);
    let table = engine.compute(&request).unwrap();
    assert_eq!(
        text(&engine, &table, &["m"]),
        "\
m;a;b;c;d;e
2026-01;2;14.50;7.250000;4;2
2026-02;0;0.00;NULL;NULL;0
2026-03;1;7.00;7.000000;7;1
2026-04;1;2.00;2.000000;2;1
Total;4;23.50;5.875000;2;2"
    );
    let absent: Vec<bool> = (0..5)
        .map(|line| table.line(&engine, line).absent)
        .collect();
    assert_eq!(absent, [false, true, false, false, false]);
}

#[test]
fn a_period_without_a_row_shows_the_value_asked() {
    let engine = engine(&ROWS);
    for (value, expected) in [
        (EmptyValue::Null, "2026-02;NULL;NULL"),
        (EmptyValue::Number(-15, 1), "2026-02;-1.5;-1.5"),
    ] {
        let request = monthly(value, vec![Measure::CountStar, Measure::Avg(2)]);
        let table = engine.compute(&request).unwrap();
        let lines = text(&engine, &table, &["m"]);
        assert_eq!(lines.lines().nth(2), Some(expected));
    }
}

#[test]
fn a_share_of_nothing_is_0_of_a_column_and_null_of_a_line() {
    let engine = engine(&ROWS);
    let request = Request {
        show_as: vec![
            ShowAs::ColumnShare { decimals: 0 },
            ShowAs::RowShare { decimals: 0 },
        ],
        ..monthly(EmptyValue::Measure, vec![Measure::CountStar; 2])
    };
    let table = engine.compute(&request).unwrap();
    let lines = text(&engine, &table, &["m"]);
    assert_eq!(lines.lines().nth(2), Some("2026-02;0\u{202F}%;NULL"));
}

#[test]
fn the_months_come_under_their_year_alone() {
    let mut rows = ROWS.to_vec();
    rows.push(["2024-11-01", "France", "1"]);
    let engine = engine(&rows);
    let request = Request {
        rows: vec![by(Unit::Year), by(Unit::Month)],
        measures: vec![Measure::CountStar],
        fill_rows: vec![filling(EmptyValue::Measure), filling(EmptyValue::Null)],
        ..Request::default()
    };
    let table = engine.compute(&request).unwrap();
    let months: Vec<String> = (0..table.line_count())
        .map(|line| {
            let path = table.line_path(&engine, line);
            let path: Vec<&str> = path.into_iter().flatten().collect();
            path.join(" ")
        })
        .collect();
    assert_eq!(
        months[..4],
        ["2024", "2024 2024-11", "2024 2024-12", "2025"]
    );
    assert_eq!(months[4], "2025 2025-01");
    assert_eq!(months[16..19], ["2026", "2026 2026-01", "2026 2026-02"]);
    // The year without a row shows its value, its months theirs.
    assert_eq!(table.value(3, 0).text(&engine).as_deref(), Some("0"));
    assert_eq!(table.value(4, 0), Value::Null);
}

#[test]
fn a_period_without_a_row_stands_in_the_columns_too() {
    let engine = engine(&ROWS);
    let request = Request {
        rows: vec![1.into()],
        columns: vec![by(Unit::Month)],
        measures: vec![Measure::Sum(2)],
        fill_columns: vec![filling(EmptyValue::Measure)],
        ..Request::default()
    };
    let table = engine.compute(&request).unwrap();
    // No row of Spain in March: its cell stays empty, February has none at all.
    assert_eq!(
        text(&engine, &table, &["c"]),
        "\
c;2026-01 / a;2026-02 / a;2026-03 / a;2026-04 / a;Total / a
France;10.50;0.00;7.00;;17.50
Spain;4.00;0.00;;2.00;6.00
Total;14.50;0.00;7.00;2.00;23.50"
    );
    let lengths = table.text_lengths(&engine, 4, 5);
    assert_eq!(
        lengths[1],
        TextLengths {
            values: 4,
            label: 7
        }
    );
}

#[test]
fn a_period_above_another_level_keeps_its_line_and_its_value() {
    let engine = engine(&ROWS);
    let request = Request {
        rows: vec![by(Unit::Month), 1.into()],
        measures: vec![Measure::CountStar],
        fill_rows: vec![filling(EmptyValue::Measure)],
        ..Request::default()
    };
    let mut table = engine.compute(&request).unwrap();
    for form in [Form::Compact, Form::Outline, Form::Tabular] {
        let layout = Layout {
            form,
            rows: Totals {
                grand_total: false,
                subtotals: vec![false],
            },
            ..Layout::default()
        };
        table.lay_out(&engine, &Order::default(), &layout).unwrap();
        let february = (0..table.line_count())
            .find(|&line| table.line_path(&engine, line) == [Some("2026-02")])
            .expect("line of February");
        assert_eq!(table.value(february, 0), Value::Count(0), "{form:?}");
    }
}

#[test]
fn a_sort_by_values_reads_those_of_the_periods_without_a_row() {
    let engine = engine(&ROWS);
    let request = monthly(EmptyValue::Number(100, 0), vec![Measure::CountStar]);
    let mut table = engine.compute(&request).unwrap();
    let order = Order {
        rows: AxisOrder {
            descending: vec![true],
            values: Some(ValueOrder {
                path: Vec::new(),
                measure: 0,
                descending: true,
            }),
        },
        ..Order::default()
    };
    table.lay_out(&engine, &order, &Layout::default()).unwrap();
    let labels: Vec<Label> = (0..5).map(|line| table.line(&engine, line).label).collect();
    let months = ["2026-02", "2026-01", "2026-04", "2026-03"].map(|text| Label::Value(Some(text)));
    assert_eq!(labels[..4], months);
    assert_eq!(labels[4], Label::Total);
}

#[test]
fn the_bounds_given_extend_the_periods_and_never_cut_them() {
    let engine = engine(&ROWS);
    let request = Request {
        fill_rows: vec![Some(Filling {
            from: Instant::parse("2025-12-31"),
            to: Instant::parse("2026-02-01"),
            ..Filling::default()
        })],
        ..monthly(EmptyValue::Measure, vec![Measure::CountStar])
    };
    let table = engine.compute(&request).unwrap();
    assert_eq!(table.line_count(), 6);
    assert_eq!(table.line(&engine, 0).label, Label::Value(Some("2025-12")));
}

#[test]
fn every_value_of_a_part_is_there() {
    let engine = engine(&ROWS);
    let request = Request {
        rows: vec![dated(Precision::Part(Part::Weekday))],
        measures: vec![Measure::CountStar],
        fill_rows: vec![filling(EmptyValue::Measure)],
        ..Request::default()
    };
    let table = engine.compute(&request).unwrap();
    // Two Mondays, a Tuesday, a Thursday.
    assert_eq!(
        text(&engine, &table, &["d"]),
        "d;a\n1;2\n2;1\n3;0\n4;1\n5;0\n6;0\n7;0\nTotal;4"
    );
}

#[test]
fn periods_too_many_are_left_out_and_told() {
    let engine = engine(&ROWS);
    let request = Request {
        rows: vec![by(Unit::Second)],
        ..monthly(EmptyValue::Measure, vec![Measure::CountStar])
    };
    let table = engine.compute(&request).unwrap();
    assert!(table.unfilled());
    assert_eq!(table.line_count(), 5);
    let months = engine.compute(&monthly(EmptyValue::Measure, Vec::new()));
    assert!(!months.unwrap().unfilled());
}

#[test]
fn a_level_without_periods_adds_none() {
    // The dates as they are, and rows without a date.
    let engine = engine(&ROWS);
    let request = Request {
        rows: vec![0.into()],
        ..monthly(EmptyValue::Measure, vec![Measure::CountStar])
    };
    assert_eq!(engine.compute(&request).unwrap().line_count(), 5);
    let mut store = Store::new(3);
    store.push_row(&[None, Some("France"), Some("1")]);
    let families = vec![Family::Date, Family::Other, Family::Exact];
    let request = monthly(EmptyValue::Measure, vec![Measure::CountStar]);
    let table = Engine::new(store, families).compute(&request).unwrap();
    assert_eq!(table.line_count(), 2);
}

#[test]
fn a_period_that_receives_its_first_row_is_no_longer_absent() {
    let mut engine = engine(&ROWS);
    let request = monthly(EmptyValue::Measure, vec![Measure::CountStar]);
    let first = engine.update(&request).unwrap();
    for row in [["2026-02-14", "Italy", "3"], ["2026-06-01", "Italy", "3"]] {
        engine.store_mut().push_row(&row.map(Some));
    }
    engine.grow();
    // The previous table still reads its own labels.
    assert_eq!(first.line(&engine, 1).label, Label::Value(Some("2026-02")));
    let table = engine.update(&request).unwrap();
    assert_eq!(
        text(&engine, &table, &["m"]),
        "m;a\n2026-01;2\n2026-02;1\n2026-03;1\n2026-04;1\n2026-05;0\n2026-06;1\nTotal;6"
    );
    let whole = engine.compute(&request).unwrap();
    assert_eq!(text(&engine, &whole, &["m"]), text(&engine, &table, &["m"]));
}
