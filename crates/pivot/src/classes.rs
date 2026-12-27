//! Classes of numbers: what a level keeps of a column of numbers, one group per
//! interval, as a precision keeps the periods of its dates. A histogram reads
//! them, and so does a pivot table.
//!
//! Classes are asked by their width, or by their number, which the engine turns
//! into a width read in the data (`Classes::settle`): the smallest of the round
//! ones, 1, 2 or 5 and their powers of ten, that gives no more classes than
//! asked, and never a fraction between whole numbers. Between two bounds, the
//! number asked is the number given: their width needs no reading of the data.
//!
//! A class holds its lower bound and leaves its upper one to the next class; the
//! last one, when a highest value is given, holds it, and ends there even if it is
//! narrower. The classes start at the lowest value given, else at multiples of
//! their width. The rows out of the bounds fall into two groups of their own,
//! `< 0` and `> 100`, so that no total loses them.
//!
//! The numbers are read exactly, as decimals of 128 bits, floats included, by their
//! shortest text: 0.3 falls into the class that starts at 0.3.

use std::cmp::Ordering;

use prisme_store::{compare_exact, format_exact, parse_exact};

/// Largest number of classes asked for.
pub const MOST_CLASSES: u32 = 10_000;

/// Digits kept beyond the first one of a width, when a bound is written that a
/// division gives: 33.33 for a third of 100.
const DIGITS: i32 = 3;

/// Exact number, scaled to a number of digits after the point.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Decimal {
    /// Number, times ten to the power of the scale.
    value: i128,
    /// Digits after the point.
    scale: u32,
}

impl Decimal {
    /// Reads a number, in digits or with an exponent. `None` for any other text, or
    /// beyond 128 bits.
    pub fn parse(text: &str) -> Option<Self> {
        let (value, scale) = parse_exact(text).or_else(|| {
            let float: f64 = text.trim().parse().ok()?;
            // The shortest text that reads back the same number, without an exponent.
            float
                .is_finite()
                .then(|| parse_exact(&format!("{float}")))?
        })?;
        Some(Self::new(value, scale))
    }

    /// A number scaled, without the zeros that end it.
    pub(crate) fn new(mut value: i128, mut scale: u32) -> Self {
        while scale > 0 && value % 10 == 0 {
            value /= 10;
            scale -= 1;
        }
        Decimal { value, scale }
    }

    /// The number at a larger scale.
    fn at(self, scale: u32) -> Option<i128> {
        let factor = 10i128.checked_pow(scale - self.scale)?;
        self.value.checked_mul(factor)
    }

    /// What is left of the number once another one is taken from it.
    fn minus(self, other: Self) -> Option<Self> {
        let scale = self.scale.max(other.scale);
        let value = self.at(scale)?.checked_sub(other.at(scale)?)?;
        Some(Self::new(value, scale))
    }

    /// Order of two numbers.
    fn order(self, other: Self) -> Ordering {
        compare_exact((self.value, self.scale), (other.value, other.scale))
    }

    /// The number as a float, for what needs no exact value.
    fn approx(self) -> f64 {
        self.value as f64 / 10f64.powi(self.scale as i32)
    }

    /// Text of the number.
    fn text(self) -> String {
        format_exact(self.value, self.scale)
    }
}

/// How classes are asked.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Size {
    /// All of one width.
    Width(Decimal),
    /// As many of them, at most, or exactly between two bounds.
    Count(u32),
}

/// Classes of the numbers of a column.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Classes {
    /// How they are asked.
    size: Size,
    /// Lowest value of the classes, `None` for that of the data.
    min: Option<Decimal>,
    /// Highest value of the classes, `None` for that of the data.
    max: Option<Decimal>,
}

/// Lowest and highest numbers of a column, and whether all are whole.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Extent {
    /// Lowest number.
    pub lowest: Decimal,
    /// Highest number.
    pub highest: Decimal,
    /// Are all the numbers whole?
    pub whole: bool,
}

impl Classes {
    /// Classes of a width. `None` for a width of 0 or below, or for bounds that
    /// leave no room.
    pub fn by_width(width: Decimal, min: Option<Decimal>, max: Option<Decimal>) -> Option<Self> {
        (width.value > 0).then(|| Self::new(Size::Width(width), min, max))?
    }

    /// Classes by their number. `None` for no class, for more than
    /// `MOST_CLASSES`, or for bounds that leave no room.
    pub fn by_count(count: u32, min: Option<Decimal>, max: Option<Decimal>) -> Option<Self> {
        (1..=MOST_CLASSES)
            .contains(&count)
            .then(|| Self::new(Size::Count(count), min, max))?
    }

    /// Classes between bounds, `None` when these leave no room.
    fn new(size: Size, min: Option<Decimal>, max: Option<Decimal>) -> Option<Self> {
        let room = match (min, max) {
            (Some(min), Some(max)) => min.order(max) == Ordering::Less,
            _ => true,
        };
        room.then_some(Classes { size, min, max })
    }

    /// Do the classes need the extent of the data to be known?
    pub(crate) fn reads_extent(&self) -> bool {
        matches!(self.size, Size::Count(_)) && (self.min.is_none() || self.max.is_none())
    }

    /// The same classes, by the round width that their number gives on some data.
    /// `None` when no width of 128 bits does.
    ///
    /// # Arguments
    ///
    /// - `extent`: numbers of the column, `None` without any.
    pub(crate) fn settle(self, extent: Option<Extent>) -> Option<Self> {
        let Size::Count(count) = self.size else {
            return Some(self);
        };
        if !self.reads_extent() {
            return Some(self);
        }
        let one = Decimal { value: 1, scale: 0 };
        let by = |width| Classes {
            size: Size::Width(width),
            ..self
        };
        let Some(extent) = extent else {
            return Some(by(one));
        };
        let low = self.min.unwrap_or(extent.lowest);
        let high = self.max.unwrap_or(extent.highest);
        if low.order(high) != Ordering::Less {
            return Some(by(one));
        }
        let range = high.minus(low)?.approx();
        let power = (range / f64::from(count)).log10().floor() as i32 - 1;
        let first = if extent.whole { power.max(0) } else { power };
        let mut widest = None;
        // Few powers of ten are enough: each one gives ten times fewer classes.
        for power in first..first + 4 {
            for digit in [1, 2, 5] {
                let width = match u32::try_from(-power) {
                    Ok(scale) => Decimal::new(digit, scale),
                    Err(_) => Decimal {
                        value: 10i128.checked_pow(power as u32)?.checked_mul(digit)?,
                        scale: 0,
                    },
                };
                let Some(given) = by(width).classing().and_then(|classing| {
                    Some(classing.index(high)?.checked_sub(classing.index(low)?)? + 1)
                }) else {
                    continue;
                };
                widest = Some(by(width));
                if given <= i64::from(count) {
                    return widest;
                }
            }
        }
        // A class alone cannot hold numbers on both sides of 0: two do.
        widest
    }

    /// The classes numbered, once settled. `None` when their bounds go beyond 128
    /// bits.
    pub(crate) fn classing(self) -> Option<Classing> {
        let zero = Decimal { value: 0, scale: 0 };
        let origin = self.min.unwrap_or(zero);
        let (span, count) = match (self.size, self.max) {
            (Size::Width(width), _) => (width, 1),
            (Size::Count(count), Some(max)) => (max.minus(origin)?, i128::from(count)),
            (Size::Count(_), None) => return None,
        };
        let mut classing = Classing {
            origin,
            span,
            count,
            min: self.min,
            max: self.max,
            last: None,
        };
        if let Some(max) = self.max {
            let (index, exact) = classing.place(max)?;
            classing.last = Some(if exact { index - 1 } else { index });
        }
        Some(classing)
    }
}

/// Where a number falls.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Class {
    /// Under the lowest value given.
    Below,
    /// In a class, by its number.
    In(i64),
    /// Over the highest value given.
    Beyond,
}

/// Classes numbered from 0, that of their origin.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Classing {
    /// Start of the class 0.
    origin: Decimal,
    /// Length of `count` classes.
    span: Decimal,
    /// Number of classes in `span`: 1, or that asked between two bounds.
    count: i128,
    /// Lowest value given.
    min: Option<Decimal>,
    /// Highest value given.
    max: Option<Decimal>,
    /// Class that holds the highest value given.
    last: Option<i64>,
}

impl Classing {
    /// Number of the class that starts at a number or before it, and whether it
    /// starts there; `None` beyond 128 bits.
    fn place(&self, number: Decimal) -> Option<(i64, bool)> {
        let from = number.minus(self.origin)?;
        let scale = from.scale.max(self.span.scale);
        let from = from.at(scale)?.checked_mul(self.count)?;
        let span = self.span.at(scale)?;
        let index = i64::try_from(from.div_euclid(span)).ok()?;
        Some((index, from.rem_euclid(span) == 0))
    }

    /// Number of the class of a number within the bounds; `None` beyond 128 bits.
    fn index(&self, number: Decimal) -> Option<i64> {
        let (index, _) = self.place(number)?;
        Some(self.last.map_or(index, |last| index.min(last)))
    }

    /// Where a cell falls; `None` for a text that is not a number, or too large.
    pub(crate) fn class(&self, cell: &str) -> Option<Class> {
        let number = Decimal::parse(cell)?;
        let beyond = |bound: Option<Decimal>, side| {
            bound.is_some_and(|bound: Decimal| number.order(bound) == side)
        };
        if beyond(self.min, Ordering::Less) {
            return Some(Class::Below);
        }
        if beyond(self.max, Ordering::Greater) {
            return Some(Class::Beyond);
        }
        self.index(number).map(Class::In)
    }

    /// First and last classes of the bounds given.
    pub(crate) fn bounds(&self) -> (Option<i64>, Option<i64>) {
        (self.min.map(|_| 0), self.last)
    }

    /// Start of a class, written.
    fn start(&self, index: i64) -> String {
        if self.count == 1 {
            let product = self.span.value.saturating_mul(i128::from(index));
            let scale = self.span.scale.max(self.origin.scale);
            let edge = Decimal::new(product, self.span.scale);
            let sum = edge.at(scale).zip(self.origin.at(scale));
            return sum.map_or_else(String::new, |(edge, origin)| {
                Decimal::new(edge.saturating_add(origin), scale).text()
            });
        }
        // A division has no exact text: it keeps enough digits to tell the classes.
        let width = self.span.approx() / self.count as f64;
        let digits = (DIGITS - width.log10().floor() as i32).max(0) as usize;
        let edge = self.origin.approx() + self.span.approx() * index as f64 / self.count as f64;
        let text = format!("{edge:.digits$}");
        Decimal::parse(&text).map_or(text, Decimal::text)
    }

    /// Label of a class, its two bounds: `10 – 20`.
    pub(crate) fn label(&self, index: i64) -> String {
        let end = match (self.last, self.max) {
            (Some(last), Some(max)) if last == index => max.text(),
            _ => self.start(index + 1),
        };
        format!("{} – {end}", self.start(index))
    }

    /// Label of the rows under the lowest value given: `< 0`.
    pub(crate) fn below(&self) -> String {
        self.min
            .map_or_else(String::new, |min| format!("< {}", min.text()))
    }

    /// Label of the rows over the highest value given: `> 100`.
    pub(crate) fn beyond(&self) -> String {
        self.max
            .map_or_else(String::new, |max| format!("> {}", max.text()))
    }

    /// Do two classes, each of its own classes, have numbers in common? A class
    /// comes under each one of the level above that it shares some with.
    pub(crate) fn meets(&self, index: i64, other: &Classing, over: i64) -> bool {
        let sides = |classing: &Classing, index: i64| {
            let width = classing.span.approx() / classing.count as f64;
            let start = classing.origin.approx() + width * index as f64;
            let end = classing
                .max
                .map_or(start + width, |max| max.approx().min(start + width));
            (start, end, width)
        };
        let (start, end, width) = sides(self, index);
        let (from, to, other_width) = sides(other, over);
        // Two sides that touch share nothing, whatever the last digit of a float.
        let least = width.min(other_width) * 1e-9;
        start < to - least && end > from + least
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Number of a text.
    fn number(text: &str) -> Decimal {
        Decimal::parse(text).unwrap()
    }

    /// Labels of some cells in some classes.
    fn labels(classes: Classes, cells: &[&str]) -> Vec<String> {
        let classing = classes.classing().unwrap();
        cells
            .iter()
            .map(|cell| match classing.class(cell).unwrap() {
                Class::Below => classing.below(),
                Class::In(index) => classing.label(index),
                Class::Beyond => classing.beyond(),
            })
            .collect()
    }

    /// First class of the numbers between two others, by the number of classes.
    fn settled(count: u32, lowest: &str, highest: &str, whole: bool) -> String {
        let extent = Extent {
            lowest: number(lowest),
            highest: number(highest),
            whole,
        };
        let classes = Classes::by_count(count, None, None).unwrap();
        labels(classes.settle(Some(extent)).unwrap(), &[lowest]).remove(0)
    }

    #[test]
    fn a_class_holds_its_lower_bound_and_leaves_the_upper_one() {
        let classes = Classes::by_width(number("10"), None, None).unwrap();
        assert_eq!(
            labels(classes, &["0", "9.99", "10", "-0.5", "-10", "1e3"]),
            [
                "0 – 10",
                "0 – 10",
                "10 – 20",
                "-10 – 0",
                "-10 – 0",
                "1000 – 1010"
            ]
        );
    }

    #[test]
    fn a_decimal_width_reads_floats_by_their_shortest_text() {
        let classes = Classes::by_width(number("0.1"), None, None).unwrap();
        assert_eq!(
            labels(classes, &["0.3", "0.7", "2.9999999999999996e-1"]),
            ["0.3 – 0.4", "0.7 – 0.8", "0.2 – 0.3"]
        );
    }

    #[test]
    fn the_bounds_start_the_classes_and_end_the_last_one() {
        let (min, max) = (Some(number("5")), Some(number("100")));
        let classes = Classes::by_width(number("30"), min, max).unwrap();
        assert_eq!(
            labels(classes, &["4", "5", "95", "100", "100.1"]),
            ["< 5", "5 – 35", "95 – 100", "95 – 100", "> 100"]
        );
        // The highest value belongs to the last class, even where another would start.
        let classes = Classes::by_width(number("25"), None, max).unwrap();
        assert_eq!(labels(classes, &["100", "-1"]), ["75 – 100", "-25 – 0"]);
    }

    #[test]
    fn a_number_of_classes_between_two_bounds_is_the_one_given() {
        let classes = Classes::by_count(3, Some(number("0")), Some(number("100"))).unwrap();
        assert!(!classes.reads_extent());
        assert_eq!(classes.settle(None), Some(classes));
        assert_eq!(
            labels(classes, &["0", "33.33", "33.34", "100"]),
            ["0 – 33.33", "0 – 33.33", "33.33 – 66.67", "66.67 – 100"]
        );
    }

    #[test]
    fn a_number_of_classes_gives_a_round_width() {
        assert_eq!(settled(20, "0", "100", false), "0 – 10");
        assert_eq!(settled(20, "3", "97", true), "0 – 5");
        assert_eq!(settled(10, "0.02", "0.93", false), "0 – 0.1");
        assert_eq!(settled(1, "4", "7", true), "0 – 10");
        assert!(settled(1, "-3", "5", true).ends_with(" – 0"));
        // Never a fraction between whole numbers.
        assert_eq!(settled(20, "1", "4", true), "1 – 2");
        assert_eq!(settled(20, "1", "4", false), "1 – 1.2");
        // One value alone, or none.
        assert_eq!(settled(20, "12.5", "12.5", false), "12 – 13");
        let none = Classes::by_count(20, None, None).unwrap().settle(None);
        assert_eq!(none, Classes::by_width(number("1"), None, None));
    }

    #[test]
    fn refuses_classes_without_room_and_cells_that_are_no_number() {
        assert_eq!(Classes::by_width(number("0"), None, None), None);
        assert_eq!(Classes::by_count(0, None, None), None);
        assert_eq!(Classes::by_count(MOST_CLASSES + 1, None, None), None);
        let same = Some(number("5"));
        assert_eq!(Classes::by_width(number("1"), same, same), None);
        let classes = Classes::by_width(number("1"), None, None).unwrap();
        for cell in ["NaN", "Infinity", "abc", "1e300"] {
            assert_eq!(classes.classing().unwrap().class(cell), None);
        }
    }

    #[test]
    fn a_class_comes_under_those_it_shares_numbers_with() {
        let classing = |width: &str| {
            let classes = Classes::by_width(number(width), None, None).unwrap();
            classes.classing().unwrap()
        };
        let (narrow, wide) = (classing("0.1"), classing("0.3"));
        let under: Vec<i64> = (-2..8)
            .filter(|&index| narrow.meets(index, &wide, 1))
            .collect();
        assert_eq!(under, [3, 4, 5]);
    }
}
