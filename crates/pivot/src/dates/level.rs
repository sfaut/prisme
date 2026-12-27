//! Level of a column at a precision: one code per period of its dates, or per
//! class of its numbers, built from the dictionary of the column.

use prisme_store::{Dictionary, FxMap, TextColumn, growth};

use super::calendar::CellDate;
use super::precision::{Periods, Precision};
use crate::classes::{Class, Classing};

/// What a cell gives at a precision, in the order of the groups: NULL first, as
/// in the grid, the cells outside of the calendar, then the periods.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
enum Slot {
    /// NULL.
    Null,
    /// A cell outside of the calendar, or that is no number.
    Outside,
    /// A number under the lowest value given to its classes.
    Below,
    /// A period or a class, by its number (`Periods`).
    Period(i64),
    /// A number over the highest value given to its classes.
    Beyond,
}

/// Level of a column at a precision, built from the dictionary of the column:
/// one read per distinct value, then one code per row. It extends to the
/// values and the rows that the dictionary gains (`extend`): the codes already
/// given never change, as those of the dictionary.
#[derive(Debug)]
pub(crate) struct DerivedLevel {
    /// Precision of the level.
    pub precision: Precision,
    /// Periods of the precision.
    pub periods: Periods,
    /// Code of each row, one code per period, NULL included.
    pub dictionary: Dictionary,
    /// Rank of each code in the order of time, NULL first as in the grid.
    pub ranks: Vec<u32>,
    /// Label of each code, `None` for NULL.
    pub(super) labels: Vec<Option<String>>,
    /// Longest label, in characters.
    pub longest: usize,
    /// Code of each slot met.
    index: FxMap<Slot, u32>,
    /// Slot of each code.
    slots: Vec<Slot>,
    /// Code of each value of the dictionary of the column.
    code_of_value: Vec<u32>,
}

impl DerivedLevel {
    /// Reads the dates of a column.
    pub(crate) fn of(cells: &TextColumn, values: &Dictionary, precision: Precision) -> Self {
        let mut level = DerivedLevel {
            precision,
            periods: precision.periods(),
            dictionary: Dictionary::default(),
            ranks: Vec::new(),
            labels: Vec::new(),
            longest: 0,
            index: FxMap::default(),
            slots: Vec::new(),
            code_of_value: Vec::new(),
        };
        level.extend(cells, values);
        level
    }

    /// Reads the values and the rows that the dictionary of the column has
    /// gained since the level was built.
    pub(crate) fn extend(&mut self, cells: &TextColumn, values: &Dictionary) {
        let known = self.slots.len();
        for &row in &values.first_rows[self.code_of_value.len()..] {
            let slot = match cells.get(row as usize) {
                Some(cell) => self.read(cell),
                None => Slot::Null,
            };
            let code = *self.index.entry(slot).or_insert_with(|| {
                self.slots.push(slot);
                self.dictionary.first_rows.push(row);
                (self.slots.len() - 1) as u32
            });
            growth::push(&mut self.code_of_value, code);
        }
        let start = self.dictionary.codes.len();
        self.dictionary.codes.reserve(values.codes.len() - start);
        for row in start..values.codes.len() {
            let value = values.codes.get(row);
            self.dictionary
                .codes
                .push(self.code_of_value[value as usize]);
        }
        if self.slots.len() == known {
            return;
        }
        for slot in &self.slots[known..] {
            let label = match slot {
                Slot::Period(period) => Some(self.periods.label(*period)),
                Slot::Below => self.classing().map(Classing::below),
                Slot::Beyond => self.classing().map(Classing::beyond),
                Slot::Null | Slot::Outside => None,
            };
            let length = label.as_deref().map_or(0, |label| label.chars().count());
            self.longest = self.longest.max(length);
            self.labels.push(label);
        }
        self.ranks = self.ranks_with(&[]);
    }

    /// Period or class of a cell.
    fn read(&self, cell: &str) -> Slot {
        let slot = match self.classing() {
            Some(classing) => classing.class(cell).map(|class| match class {
                Class::Below => Slot::Below,
                Class::In(index) => Slot::Period(index),
                Class::Beyond => Slot::Beyond,
            }),
            None => CellDate::parse(cell)
                .and_then(|date| self.periods.index(date))
                .map(Slot::Period),
        };
        slot.unwrap_or(Slot::Outside)
    }

    /// Classes of the level, `None` for periods.
    fn classing(&self) -> Option<&Classing> {
        match &self.periods {
            Periods::Classes(classing) => Some(classing),
            _ => None,
        }
    }

    /// Drops what only the values to come need, once the column has
    /// received its last row: the code of each value of the column.
    pub(crate) fn seal(&mut self) {
        self.code_of_value = Vec::new();
        self.dictionary.codes.shrink_to_fit();
    }

    /// Code of the cells outside of the calendar, `None` without any.
    pub(super) fn outside(&self) -> Option<u32> {
        self.index.get(&Slot::Outside).copied()
    }

    /// First of some rows whose cell is outside of the calendar.
    pub(crate) fn first_outside(&self, rows: &[u32]) -> Option<u32> {
        let code = self.outside()?;
        rows.iter()
            .copied()
            .find(|&row| self.dictionary.codes.get(row as usize) == code)
    }

    /// Label of the period of a row, `None` for NULL.
    pub(crate) fn label(&self, row: u32) -> Option<&str> {
        self.code_label(self.dictionary.codes.get(row as usize))
    }

    /// Label of a code, `None` for NULL or for the cells outside of the calendar.
    pub(crate) fn code_label(&self, code: u32) -> Option<&str> {
        self.labels[code as usize].as_deref()
    }

    /// Is this the code of the cells outside of the calendar?
    pub(crate) fn is_outside(&self, code: u32) -> bool {
        self.outside() == Some(code)
    }

    /// Number of the period of a code, `None` for NULL and for the cells outside
    /// of the calendar.
    pub(crate) fn period(&self, code: u32) -> Option<i64> {
        match self.slots[code as usize] {
            Slot::Period(period) => Some(period),
            _ => None,
        }
    }

    /// Ranks of the codes of the level and of periods added after them, in the
    /// order of the groups.
    pub(crate) fn ranks_with(&self, added: &[i64]) -> Vec<u32> {
        let slots = self.slots.iter().copied();
        let slots: Vec<Slot> = slots
            .chain(added.iter().copied().map(Slot::Period))
            .collect();
        let mut order: Vec<u32> = (0..slots.len() as u32).collect();
        order.sort_unstable_by_key(|&code| slots[code as usize]);
        crate::ranking::ranks_of(&order)
    }

    /// Code of a period, `None` when no row holds it.
    pub(crate) fn code_of(&self, period: i64) -> Option<u32> {
        self.index.get(&Slot::Period(period)).copied()
    }

    /// Labels of the periods in the order of time, NULL first, without the cells
    /// outside of the calendar, which have no period to offer.
    pub(crate) fn listed(&self) -> Vec<Option<&str>> {
        let mut codes: Vec<u32> = (0..self.labels.len() as u32)
            .filter(|&code| !self.is_outside(code))
            .collect();
        codes.sort_unstable_by_key(|&code| self.ranks[code as usize]);
        codes.iter().map(|&code| self.code_label(code)).collect()
    }
}
