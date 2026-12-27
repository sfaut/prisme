//! Benchmark of the periods of the Pivoteur: what each kind of precision of
//! the dates costs the first time, when the engine reads the dates of the
//! column, then for a table alone, and what the periods without a row add, on
//! the engine of Prisme (`prisme-pivot`), native, on one thread.
//!
//! The question is that of a chart: `SUM` of an amount by period in the rows and
//! by channel in the columns. Dates to the second, spread at random over 1,096
//! days, one row in two leaving out the first half of each hour, so that some
//! quarters of an hour hold no row. Each step keeps the fastest of 3 passes.
//!
//! `cargo run --release --manifest-path bench/periods/Cargo.toml --target-dir
//! target/periods-bench -- [rows]`, from the root of the repository, 1,000,000
//! rows by default. The results go to stdout, as a Markdown table.

use std::time::{Duration, Instant};

use prisme_pivot::{
    Engine, Family, Filling, Level, Measure, Part, Precision, Request, Slice, Unit,
};
use prisme_store::Store;

/// Number of passes of each step; the fastest one is kept.
const PASSES: usize = 3;

/// Channels of the rows.
const CHANNELS: [&str; 4] = ["web", "magasin", "telephone", "partenaire"];

/// Days of each month from January 2024 to December 2026, one leap year first.
const MONTHS: [u32; 12] = [31, 28, 31, 30, 31, 30, 31, 31, 30, 31, 30, 31];

/// Pseudo-random generator Mulberry32, as in `bench/pivot`.
struct Rng(u32);

impl Rng {
    /// Next number, between 0 and `bound` - 1.
    fn below(&mut self, bound: u32) -> u32 {
        self.0 = self.0.wrapping_add(0x6d2b_79f5);
        let a = self.0;
        let mut t = (a ^ (a >> 15)).wrapping_mul(1 | a);
        t = t.wrapping_add((t ^ (t >> 7)).wrapping_mul(61 | t)) ^ t;
        (t ^ (t >> 14)) % bound
    }
}

/// Text of a day, counted from 2024-01-01.
fn day_text(mut day: u32) -> String {
    let mut year = 2024;
    loop {
        for (month, &length) in MONTHS.iter().enumerate() {
            let length = length + u32::from(month == 1 && year == 2024);
            if day < length {
                return format!("{year}-{:02}-{:02}", month + 1, day + 1);
            }
            day -= length;
        }
        year += 1;
    }
}

/// Engine of `count` rows: an instant, a channel, an amount.
fn engine(count: usize) -> Engine {
    let mut rng = Rng(42);
    let mut store = Store::new(3);
    for _ in 0..count {
        let day = day_text(rng.below(1_096));
        let minute = rng.below(30) + 30 * u32::from(rng.below(8) > 0);
        let instant = format!(
            "{day} {:02}:{minute:02}:{:02}",
            rng.below(24),
            rng.below(60)
        );
        let amount = format!("{}.{:02}", rng.below(1_000), rng.below(100));
        let channel = CHANNELS[rng.below(4) as usize];
        store.push_row(&[Some(&*instant), Some(channel), Some(&*amount)]);
    }
    Engine::new(store, vec![Family::Datetime, Family::Other, Family::Exact])
}

/// Question of the chart at a precision, with the periods without a row or
/// without them.
fn request(precision: Precision, filled: bool) -> Request {
    Request {
        rows: vec![Level {
            column: 0,
            precision: Some(precision),
        }],
        columns: vec![1.into()],
        measures: vec![Measure::Sum(2)],
        fill_rows: vec![filled.then(Filling::default)],
        ..Request::default()
    }
}

/// Fastest of `PASSES` runs of a step.
fn fastest(mut step: impl FnMut()) -> Duration {
    (0..PASSES)
        .map(|_| {
            let started = Instant::now();
            step();
            started.elapsed()
        })
        .min()
        .expect("one pass at least")
}

/// Duration for the table, in milliseconds.
fn ms(duration: Duration) -> String {
    format!("{:.1} ms", duration.as_secs_f64() * 1_000.0)
}

fn main() {
    let count: usize = std::env::args()
        .nth(1)
        .map_or(1_000_000, |arg| arg.parse().expect("a number of rows"));
    eprintln!("generating {count} rows");
    let engine = engine(count);
    let slice = |every, unit| Precision::Slice(Slice::new(every, unit, None).expect("a slice"));
    println!(
        "| {count} rows | Periods | First table | Table | With the periods without a row | Periods added |"
    );
    println!("|---|---|---|---|---|---|");
    for (name, precision) in [
        ("month", Precision::Period(Unit::Month)),
        ("day", Precision::Period(Unit::Date)),
        ("5 months", slice(5, Unit::Month)),
        ("hour", Precision::Period(Unit::Hour)),
        ("30 minutes", slice(30, Unit::Minute)),
        ("20 minutes", slice(20, Unit::Minute)),
        ("10 minutes", slice(10, Unit::Minute)),
        ("day of the week", Precision::Part(Part::Weekday)),
    ] {
        let compute = |filled| {
            engine
                .compute(&request(precision, filled))
                .expect("the table")
        };
        // The first table reads the dates; the next ones find their periods.
        let started = Instant::now();
        let lines = compute(false).line_count();
        let first = started.elapsed();
        let table = fastest(|| drop(compute(false)));
        let filled = fastest(|| drop(compute(true)));
        let with = compute(true);
        let added = if with.unfilled() {
            "too many".to_owned()
        } else {
            (with.line_count() - lines).to_string()
        };
        println!(
            "| {name} | {} | {} | {} | {} | {added} |",
            lines - 1,
            ms(first),
            ms(table),
            ms(filled),
        );
    }
}
