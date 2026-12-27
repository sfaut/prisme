//! Periods without a row: the nodes a level of dates adds to its axis for the
//! periods that no row holds, so that a table or a chart that goes from January
//! to March shows that February is empty.
//!
//! The groups are computed first, on the rows alone; the nodes added after them
//! have no group, and show the value the level gives them (`EmptyValue`). A
//! level offers the periods from the first to the last date of the table, or
//! those of its bounds, under each node of the level above; under a period of the
//! same column, only those it holds (`Periods::under`).

use prisme_store::{FxMap, FxSet};

use crate::dates::{Ancestor, DerivedLevel, Instant};
use crate::groups::{Node, Tree};
use crate::measures::{State, Value};
use crate::ranking::ranks_of;
use crate::{Engine, Error, Level, Measure, ShowAs};

/// Most periods added to an axis: beyond, a period too short for the time
/// covered would fill the memory without being readable.
pub const MOST_ABSENT: usize = 100_000;

/// Value a period without a row shows.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum EmptyValue {
    /// That of the measure on no row: 0 for a count or a sum, NULL for the
    /// others, as an average of 0 would read as a real figure.
    #[default]
    Measure,
    /// NULL.
    Null,
    /// A number, scaled to the number of digits after the point given with it.
    Number(i128, u32),
}

/// Periods without a row a level shows.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Filling {
    /// Value they show.
    pub value: EmptyValue,
    /// Instant whose period comes first, if no date is before it.
    pub from: Option<Instant>,
    /// Instant whose period comes last, if no date is after it.
    pub to: Option<Instant>,
}

/// Periods of a level, those its nodes add included.
#[derive(Debug)]
struct FilledLevel {
    /// Codes of the level when the table was computed: the periods added take
    /// the next ones.
    known: u32,
    /// Period of each code added.
    added: Vec<i64>,
    /// Label of each code added.
    labels: Vec<String>,
    /// Rank of each code, in the order of time.
    ranks: Vec<u32>,
    /// Value of the nodes added.
    value: EmptyValue,
}

/// Nodes added to an axis.
#[derive(Debug, Default)]
pub struct AbsentNodes {
    /// First node added: every node from this one on is.
    first: usize,
    /// Is each node added without a child?
    leaves: Vec<bool>,
    /// Each level that adds nodes, the outermost first.
    levels: Vec<Option<FilledLevel>>,
    /// Were the periods too many to be added (`MOST_ABSENT`)?
    pub overflow: bool,
}

impl AbsentNodes {
    /// Adds to a tree the nodes of the periods without a row.
    ///
    /// # Arguments
    ///
    /// - `levels`: levels of the axis;
    /// - `fillings`: periods each one shows, by index; a level left out shows
    ///   those of its rows alone, as does one without a precision;
    /// - `tree`: nodes of the axis, which gains the others.
    pub(crate) fn add(
        engine: &Engine,
        levels: &[Level],
        fillings: &[Option<Filling>],
        tree: &mut Tree,
    ) -> Result<Self, Error> {
        let first = tree.nodes.len();
        let mut absent = AbsentNodes {
            first,
            ..AbsentNodes::default()
        };
        for index in 0..levels.len() {
            let filling = fillings.get(index).copied().flatten();
            let filled = match filling {
                Some(filling) => absent.fill(engine, levels, index, filling, tree)?,
                None => None,
            };
            if absent.overflow {
                tree.nodes.truncate(first);
                absent.levels = Vec::new();
                return Ok(absent);
            }
            absent.levels.push(filled);
        }
        absent.leaves = vec![true; tree.nodes.len() - first];
        for node in &tree.nodes[first..] {
            if let Some(parent) = (node.parent as usize).checked_sub(first) {
                absent.leaves[parent] = false;
            }
        }
        Ok(absent)
    }

    /// Adds the nodes of a level. `None` for a level that has no periods, or
    /// whose rows have no date.
    fn fill(
        &mut self,
        engine: &Engine,
        levels: &[Level],
        index: usize,
        filling: Filling,
        tree: &mut Tree,
    ) -> Result<Option<FilledLevel>, Error> {
        let Level { column, precision } = levels[index];
        let Some(precision) = precision else {
            return Ok(None);
        };
        let derived = engine.derived(column, precision)?;
        let present: FxSet<(u32, u32)> = tree
            .nodes
            .iter()
            .filter(|node| node.depth as usize == index + 1)
            .map(|node| (node.parent, node.code))
            .collect();
        let Some(range) = range(derived, &present, filling) else {
            return Ok(None);
        };
        let mut filled = FilledLevel {
            known: derived.dictionary.len() as u32,
            added: Vec::new(),
            labels: Vec::new(),
            ranks: Vec::new(),
            value: filling.value,
        };
        let mut codes: FxMap<i64, u32> = FxMap::default();
        let mut offered: FxMap<Vec<i64>, Vec<i64>> = FxMap::default();
        for parent in 0..tree.nodes.len() as u32 {
            if tree.nodes[parent as usize].depth as usize != index {
                continue;
            }
            let Some(ancestors) = self.ancestors(engine, levels, column, tree, parent)? else {
                continue;
            };
            let key: Vec<i64> = ancestors.iter().map(|&(_, period)| period).collect();
            if !offered.contains_key(&key) {
                match derived.periods.under(range, &ancestors, MOST_ABSENT) {
                    Some(periods) => offered.insert(key.clone(), periods),
                    None => {
                        self.overflow = true;
                        return Ok(None);
                    }
                };
            }
            for &period in &offered[&key] {
                let code = derived.code_of(period).unwrap_or_else(|| {
                    *codes.entry(period).or_insert_with(|| {
                        filled.added.push(period);
                        filled.labels.push(derived.periods.label(period));
                        filled.known + filled.added.len() as u32 - 1
                    })
                });
                if !present.contains(&(parent, code)) {
                    tree.nodes.push(Node {
                        parent,
                        code,
                        row: u32::MAX,
                        depth: index as u32 + 1,
                    });
                }
            }
            if tree.nodes.len() - self.first > MOST_ABSENT {
                self.overflow = true;
                return Ok(None);
            }
        }
        filled.ranks = ranks(derived, &filled.added);
        Ok(Some(filled))
    }

    /// Periods of a node and of those above it that read the dates of a column.
    /// `None` when one of them has no period: a missing date, or a date as it is.
    fn ancestors(
        &self,
        engine: &Engine,
        levels: &[Level],
        column: usize,
        tree: &Tree,
        node: u32,
    ) -> Result<Option<Vec<Ancestor>>, Error> {
        let mut ancestors = Vec::new();
        let mut node = tree.nodes[node as usize];
        while node.depth > 0 {
            let index = node.depth as usize - 1;
            if levels[index].column == column {
                let Some(precision) = levels[index].precision else {
                    return Ok(None);
                };
                let derived = engine.derived(column, precision)?;
                let added = self.levels[index].as_ref().and_then(|level| {
                    Some(level.added[node.code.checked_sub(level.known)? as usize])
                });
                let Some(period) = added.or_else(|| derived.period(node.code)) else {
                    return Ok(None);
                };
                ancestors.push((derived.periods, period));
            }
            node = tree.nodes[node.parent as usize];
        }
        Ok(Some(ancestors))
    }

    /// Was a node added?
    pub(crate) fn holds(&self, node: u32) -> bool {
        node as usize >= self.first
    }

    /// Was a node added, without a child? Its line holds its values even where
    /// the subtotal of its level is not shown, as no line below does.
    pub(crate) fn is_leaf(&self, node: u32) -> bool {
        self.holds(node) && self.leaves[node as usize - self.first]
    }

    /// A node added of each level that adds some: the cells of a level show one
    /// value per measure.
    pub(crate) fn first_of_levels(&self, tree: &Tree) -> Vec<u32> {
        let mut depths = Vec::new();
        (self.first..tree.nodes.len())
            .filter(|&node| {
                let depth = tree.nodes[node].depth;
                let new = !depths.contains(&depth);
                if new {
                    depths.push(depth);
                }
                new
            })
            .map(|node| node as u32)
            .collect()
    }

    /// Ranks of the codes of a level, those of the codes added included;
    /// `ranks` for a level that adds none.
    pub(crate) fn ranks<'a>(&'a self, level: usize, ranks: &'a [u32]) -> &'a [u32] {
        match self.levels.get(level) {
            Some(Some(filled)) => &filled.ranks,
            _ => ranks,
        }
    }

    /// Label of a node added.
    pub(crate) fn label<'a>(
        &'a self,
        engine: &'a Engine,
        level: Level,
        node: &Node,
    ) -> Option<&'a str> {
        let filled = self.levels[node.depth as usize - 1].as_ref()?;
        match node.code.checked_sub(filled.known) {
            Some(added) => Some(&filled.labels[added as usize]),
            None => engine
                .derived(level.column, level.precision?)
                .ok()?
                .code_label(node.code),
        }
    }

    /// Value of the cells of a node added.
    ///
    /// # Arguments
    ///
    /// - `node`: the node;
    /// - `nothing`: value of the measure on no row (`nothing`).
    pub(crate) fn value<'a>(&self, node: &Node, nothing: Value<'a>) -> Value<'a> {
        match self.levels[node.depth as usize - 1]
            .as_ref()
            .map(|level| level.value)
        {
            Some(EmptyValue::Number(number, scale)) => Value::Exact(number, scale),
            Some(EmptyValue::Null) => Value::Null,
            _ => nothing,
        }
    }
}

/// First and last periods a level covers: those of its nodes, or of its bounds
/// beyond them. `None` when no node has a period.
fn range(
    derived: &DerivedLevel,
    present: &FxSet<(u32, u32)>,
    filling: Filling,
) -> Option<(i64, i64)> {
    let held = present.iter().filter_map(|&(_, code)| derived.period(code));
    let (first, last) = held.fold(None, |range: Option<(i64, i64)>, period| {
        Some(range.map_or((period, period), |(first, last)| {
            (first.min(period), last.max(period))
        }))
    })?;
    let bound = |bound: Option<Instant>| bound.map(|instant| derived.periods.at(instant));
    Some((
        bound(filling.from).map_or(first, |from| from.min(first)),
        bound(filling.to).map_or(last, |to| to.max(last)),
    ))
}

/// Rank of each code of a level and of the periods added after them, in the
/// order of time, what has no period first, as in the level.
fn ranks(derived: &DerivedLevel, added: &[i64]) -> Vec<u32> {
    let known = derived.dictionary.len() as u32;
    let mut order: Vec<u32> = (0..known + added.len() as u32).collect();
    order.sort_unstable_by_key(|&code| match code.checked_sub(known) {
        Some(index) => (Some(added[index as usize]), 0),
        None => (derived.period(code), derived.ranks[code as usize]),
    });
    ranks_of(&order)
}

/// Value of a measure on no row: 0 for a count or a sum, NULL for the others. A
/// share of the total of a column is 0 where the value is; one of the total of a
/// line, which is 0 too, is NULL.
pub(crate) fn nothing(measure: &Measure, show_as: ShowAs, state: &State) -> Value<'static> {
    let adds = matches!(
        measure,
        Measure::CountStar
            | Measure::Count(_)
            | Measure::CountDistinct(_)
            | Measure::Sum(_)
            | Measure::SumDistinct(_)
    );
    match (adds, show_as) {
        (false, _) | (_, ShowAs::RowShare { .. }) => Value::Null,
        (true, ShowAs::ColumnShare { decimals }) => Value::Share(0, u32::from(decimals)),
        (true, ShowAs::Value) => state.zero(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::dates::{Periods, Precision, Unit};

    #[test]
    fn the_ranks_put_the_periods_added_in_the_order_of_time() {
        let mut column = prisme_store::TextColumn::default();
        for cell in [Some("2026-03-01"), None, Some("2026-01-01")] {
            column.push(cell);
        }
        let values = prisme_store::Dictionary::of(&column);
        let level = DerivedLevel::of(&column, &values, Precision::Period(Unit::Month));
        let march = level.period(0).expect("period of March");
        // NULL, January, February (added), March.
        assert_eq!(ranks(&level, &[march - 1]), [3, 0, 1, 2]);
        assert!(matches!(level.periods, Periods::Slices(_)));
    }
}
