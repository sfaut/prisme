//! Order of the values of a column (`Ranking`): its codes in the order of
//! their texts or of their numbers, extended to the codes a dictionary
//! gains, and the rank of each code.

use std::cmp::Ordering;

use prisme_store::{Bounds, Dictionary, TextColumn};

use crate::Numbers;

/// Rank of each code, from the codes in their order.
pub(crate) fn ranks_of(order: &[u32]) -> Vec<u32> {
    let mut ranks = vec![0u32; order.len()];
    for (rank, &code) in order.iter().enumerate() {
        ranks[code as usize] = rank as u32;
    }
    ranks
}

/// Codes of a column in the order of their values, and the rank of each code.
/// The codes a dictionary gains are sorted alone, then merged into the order
/// of the others: an equal value ranks after those already there, as a stable
/// sort of all the codes ranks it. Each new code finds its place by an
/// exponential search from that of the previous one: a merge compares
/// `n log(d / n)` values for `n` new codes among `d`, without reading the
/// values of all the codes.
///
/// Each code keeps, in the same order, the key that reads its value: the
/// place of its text, or the row of its number. A comparison reads the keys
/// one after the other, and the values alone in the column, without going
/// through the first row of each code (`docs/reference/PERFORMANCES.md`,
/// chapter 17).
#[derive(Debug)]
pub(crate) struct Ranking<K> {
    /// Codes, in the order of their values.
    pub(crate) order: Vec<u32>,
    /// Key of each code of `order`, in the same order.
    pub(crate) keys: Vec<K>,
    /// Rank of each code.
    pub(crate) ranks: Vec<u32>,
}

impl<K> Default for Ranking<K> {
    fn default() -> Self {
        Ranking {
            order: Vec::new(),
            keys: Vec::new(),
            ranks: Vec::new(),
        }
    }
}

impl<K> Ranking<K> {
    /// Drops the order and the keys of the codes, which only the values to
    /// come need, once the column has received its last row.
    pub(crate) fn seal(&mut self) {
        self.order = Vec::new();
        self.keys = Vec::new();
    }
}

impl<K: Copy> Ranking<K> {
    /// Ranks the codes after those already ranked, up to `codes`, excluded.
    ///
    /// # Arguments
    ///
    /// - `key`: key of a code;
    /// - `compare`: comparison of the values of two keys.
    pub(crate) fn extend(
        &mut self,
        codes: usize,
        key: impl Fn(u32) -> K,
        compare: impl Fn(K, K) -> Ordering,
    ) {
        let start = self.order.len() as u32;
        let end = codes as u32;
        if end <= start {
            return;
        }
        let mut new: Vec<(K, u32)> = (start..end).map(|code| (key(code), code)).collect();
        new.sort_by(|a, b| compare(a.0, b.0));
        let (old, old_keys) = (
            std::mem::take(&mut self.order),
            std::mem::take(&mut self.keys),
        );
        let mut order = Vec::with_capacity(codes);
        let mut keys = Vec::with_capacity(codes);
        let mut from = 0;
        for (new_key, code) in new {
            // The first code already ranked after the new one, past the
            // equal values: bounded by doubling steps, then found within.
            let rest = &old_keys[from..];
            let before = |&ranked: &K| compare(ranked, new_key).is_le();
            let mut bound = 1;
            while bound < rest.len() && before(&rest[bound - 1]) {
                bound *= 2;
            }
            let place = from + rest[..bound.min(rest.len())].partition_point(before);
            order.extend_from_slice(&old[from..place]);
            keys.extend_from_slice(&old_keys[from..place]);
            order.push(code);
            keys.push(new_key);
            from = place;
        }
        order.extend_from_slice(&old[from..]);
        keys.extend_from_slice(&old_keys[from..]);
        self.ranks = ranks_of(&order);
        self.order = order;
        self.keys = keys;
    }
}

/// Ranks the values of a column after those already ranked, in the binary
/// order of their texts, NULL first.
pub(crate) fn rank_texts(
    ranking: &mut Ranking<Bounds>,
    dictionary: &Dictionary,
    cells: &TextColumn,
) {
    ranking.extend(
        dictionary.len(),
        |code| cells.bounds(dictionary.first_rows[code as usize] as usize),
        |a, b| cells.text_of(a).cmp(&cells.text_of(b)),
    );
}

/// Ranks the values of a column of numbers after those already ranked, as
/// `MIN` and `MAX` compare them: by value, a `NaN` after the others. The key
/// of a value is the row of its number.
pub(crate) fn rank_numbers(ranking: &mut Ranking<u32>, dictionary: &Dictionary, numbers: &Numbers) {
    let key = |code: u32| dictionary.first_rows[code as usize];
    match numbers {
        Numbers::Exact(numbers) => ranking.extend(dictionary.len(), key, |a, b| {
            numbers
                .values
                .get(a as usize)
                .cmp(&numbers.values.get(b as usize))
        }),
        Numbers::Float(numbers) => ranking.extend(dictionary.len(), key, |a, b| {
            numbers.values[a as usize].total_cmp(&numbers.values[b as usize])
        }),
    }
}
