//! Layout of a computed table: its lines and its columns, among the nodes of
//! each axis, which hold every subtotal and the grand total.
//!
//! - Lines, the grand total last. In compact and outline forms, a group has a
//!   line above those of its members, which stays empty without its subtotal.
//!   In tabular form, the line of a group comes after those of its members,
//!   and only with its subtotal.
//! - Columns: one group of columns per node of the columns, a group after
//!   its members (its subtotal to their right), the grand total last; one
//!   column per measure in each group. A total not shown has no column.
//!
//! The nodes of each level follow the ranks of their values, given by the
//! page in the order of the grid. A sort or another layout lays the same nodes
//! out again (`Order`, `Layout`), without computing anything.

use std::cell::OnceCell;
use std::cmp::Ordering;

use crate::absent::AbsentNodes;
use crate::groups::{Groups, Tree};
use crate::measures::{Longest, SortKey, State, Value};
use crate::{AxisOrder, Engine, Error, Form, Layout, Level, Order};

/// Label of a line or of a level of the header of a column.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Label<'a> {
    /// Value of a level: its text, `None` for NULL.
    Value(Option<&'a str>),
    /// Total of the levels it covers.
    Total,
}

/// Line of the table.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Line<'a> {
    /// Depth of its node: 0 for the grand total, the number of the level
    /// otherwise.
    pub depth: usize,
    /// Label: the value of its level, or `Total` for the grand total.
    pub label: Label<'a>,
    /// Number of levels it shares with the previous line: the labels that
    /// tabular form does not repeat.
    pub shared: usize,
    /// Is it the line of a period without a row (`Filling`), with no line
    /// under it?
    pub absent: bool,
}

/// Header of a column of the table.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Header<'a> {
    /// Node of the columns of the column.
    pub node: u32,
    /// Node and value of each level of the column, the outermost first: the
    /// columns that share a node at a level share its header cell there.
    pub path: Vec<(u32, Option<&'a str>)>,
    /// Is the column a subtotal or the grand total? Its header then reads
    /// `Total` on the level after its path.
    pub total: bool,
    /// Measure of the column, `None` without any measure.
    pub measure: Option<usize>,
    /// Is it the column of a period without a row (`Filling`), with no
    /// column under it?
    pub absent: bool,
}

/// Lengths of the texts of a column of values, in characters: what its width
/// fits.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct TextLengths {
    /// Longest text among its values.
    pub values: usize,
    /// Text of its header on the last level of the columns: the value of its
    /// node there, or the total that covers it; 0 without any level of columns.
    pub label: usize,
}

/// Axis of a table.
#[derive(Clone, Copy)]
enum Axis {
    /// Rows: its nodes make the lines.
    Rows,
    /// Columns.
    Columns,
}

/// What orders the children of a node.
#[derive(Clone, Copy)]
struct Siblings<'a> {
    /// Rank of the value `code` of the level `level` (0 for the outermost):
    /// `ranks[level][code]`.
    ranks: &'a [&'a [u32]],
    /// Is each level in descending order? A level left out is ascending.
    descending: &'a [bool],
    /// Key of each node, and is their order descending?
    keys: Option<(&'a [SortKey<'a>], bool)>,
}

impl<'a> Siblings<'a> {
    /// The labels alone, in ascending order.
    fn by_labels(ranks: &'a [&'a [u32]]) -> Self {
        Siblings {
            ranks,
            descending: &[],
            keys: None,
        }
    }

    /// The order asked for an axis, with the keys of its nodes.
    fn of_axis(
        ranks: &'a [&'a [u32]],
        axis: &'a AxisOrder,
        keys: Option<&'a [SortKey<'a>]>,
    ) -> Self {
        let direction = axis.values.as_ref().map(|values| values.descending);
        Siblings {
            ranks,
            descending: &axis.descending,
            keys: keys.zip(direction),
        }
    }

    /// Compares two children of one node: by their keys, then by their labels.
    fn compare(&self, tree: &Tree, a: u32, b: u32) -> Ordering {
        let by_key = self.keys.map_or(Ordering::Equal, |(keys, descending)| {
            let order = keys[a as usize].compare(keys[b as usize]);
            if descending { order.reverse() } else { order }
        });
        by_key.then_with(|| {
            let (a, b) = (&tree.nodes[a as usize], &tree.nodes[b as usize]);
            let level = a.depth as usize - 1;
            let ranks = self.ranks[level];
            let order = ranks[a.code as usize].cmp(&ranks[b.code as usize]);
            if self.descending.get(level) == Some(&true) {
                order.reverse()
            } else {
                order
            }
        })
    }
}

/// Children of each node of a tree, in their order: those of node `n` are
/// `order[starts[n]..starts[n + 1]]`.
struct Children {
    /// Nodes other than the root, grouped by parent, in their order.
    order: Vec<u32>,
    /// Start of the children of each node in `order`, then its length.
    starts: Vec<u32>,
}

impl Children {
    /// Sorts the children of each node.
    fn new(tree: &Tree, siblings: Siblings) -> Self {
        let mut order: Vec<u32> = (1..tree.nodes.len() as u32).collect();
        order.sort_unstable_by(|&a, &b| {
            let (first, second) = (&tree.nodes[a as usize], &tree.nodes[b as usize]);
            first
                .parent
                .cmp(&second.parent)
                .then_with(|| siblings.compare(tree, a, b))
        });
        let mut starts = vec![0u32; tree.nodes.len() + 1];
        for &id in &order {
            starts[tree.nodes[id as usize].parent as usize + 1] += 1;
        }
        for index in 1..starts.len() {
            starts[index] += starts[index - 1];
        }
        Children { order, starts }
    }

    /// Children of `node`.
    fn of(&self, node: u32) -> &[u32] {
        &self.order[self.starts[node as usize] as usize..self.starts[node as usize + 1] as usize]
    }

    /// Nodes, each one before its children, the root last.
    fn parents_first(&self) -> Vec<u32> {
        let mut lines = Vec::with_capacity(self.order.len() + 1);
        let mut stack: Vec<u32> = self.of(0).iter().rev().copied().collect();
        while let Some(node) = stack.pop() {
            lines.push(node);
            stack.extend(self.of(node).iter().rev());
        }
        lines.push(0);
        lines
    }

    /// Nodes, each one after its children, the root last.
    fn parents_last(&self) -> Vec<u32> {
        let mut columns = Vec::with_capacity(self.order.len() + 1);
        let mut stack = vec![(0u32, false)];
        while let Some((node, expanded)) = stack.pop() {
            let children = self.of(node);
            if expanded || children.is_empty() {
                columns.push(node);
            } else {
                stack.push((node, true));
                stack.extend(children.iter().rev().map(|&child| (child, false)));
            }
        }
        columns
    }
}

/// Ranks of the values of each level of an axis, those of its periods without a
/// row included.
fn with_absent<'a>(absent: &'a AbsentNodes, ranks: &[&'a [u32]]) -> Vec<&'a [u32]> {
    (0..)
        .zip(ranks)
        .map(|(level, ranks)| absent.ranks(level, ranks))
        .collect()
}

/// Computed table.
#[derive(Debug)]
pub struct Table {
    /// Groups, all sets included.
    groups: Groups,
    /// Tree of the rows.
    rows: Tree,
    /// Tree of the columns.
    columns: Tree,
    /// Nodes of the rows for the periods without a row.
    absent_rows: AbsentNodes,
    /// Nodes of the columns for the periods without a row.
    absent_columns: AbsentNodes,
    /// Value of each measure on no row.
    nothing: Vec<Value<'static>>,
    /// Levels of the rows, then of the columns.
    levels: Vec<Level>,
    /// Number of levels of the rows.
    row_levels: usize,
    /// Number of levels of the columns.
    column_levels: usize,
    /// Node of the rows of each line.
    lines: Vec<u32>,
    /// Node of the columns of each group of columns.
    column_nodes: Vec<u32>,
    /// Layout of the lines and of the columns.
    layout: Layout,
    /// Columns per group of columns: one per measure, one without a measure
    /// when the table has levels of columns.
    slots: usize,
    /// States of each measure.
    states: Vec<State>,
    /// Number of finest groups.
    finest_groups: usize,
    /// Number of rows taken into account.
    selected_rows: usize,
    /// Longest text of the values of each measure, by node of the columns and
    /// depth of the rows (`longest_values`), read once: no layout changes it.
    longest: OnceCell<Vec<Vec<Longest>>>,
}

/// Parts of a table computed by the engine.
pub struct Parts {
    /// Groups, all sets included.
    pub groups: Groups,
    /// Tree of the rows.
    pub rows: Tree,
    /// Tree of the columns.
    pub columns: Tree,
    /// Nodes of the rows for the periods without a row, at the end of the tree.
    pub absent_rows: AbsentNodes,
    /// Nodes of the columns for the periods without a row.
    pub absent_columns: AbsentNodes,
    /// Value of each measure on no row.
    pub nothing: Vec<Value<'static>>,
    /// Levels of the rows.
    pub row_levels: Vec<Level>,
    /// Levels of the columns.
    pub column_levels: Vec<Level>,
    /// States of each measure.
    pub states: Vec<State>,
    /// Number of finest groups.
    pub finest_groups: usize,
    /// Number of rows taken into account.
    pub selected_rows: usize,
}

impl Table {
    /// Lays out the parts of a table.
    ///
    /// `row_ranks` and `column_ranks` give the rank of each value of each
    /// level, by code.
    pub fn new(parts: Parts, row_ranks: &[&[u32]], column_ranks: &[&[u32]]) -> Self {
        let row_ranks = with_absent(&parts.absent_rows, row_ranks);
        let column_ranks = with_absent(&parts.absent_columns, column_ranks);
        let lines = Children::new(&parts.rows, Siblings::by_labels(&row_ranks)).parents_first();
        let column_nodes =
            Children::new(&parts.columns, Siblings::by_labels(&column_ranks)).parents_last();
        let (row_levels, column_levels) = (parts.row_levels.len(), parts.column_levels.len());
        let measures = parts.states.len();
        let slots = if column_levels > 0 {
            measures.max(1)
        } else {
            measures
        };
        let mut levels = parts.row_levels;
        levels.extend(parts.column_levels);
        Table {
            groups: parts.groups,
            rows: parts.rows,
            columns: parts.columns,
            absent_rows: parts.absent_rows,
            absent_columns: parts.absent_columns,
            nothing: parts.nothing,
            levels,
            row_levels,
            column_levels,
            lines,
            column_nodes,
            layout: Layout::default(),
            slots,
            states: parts.states,
            finest_groups: parts.finest_groups,
            selected_rows: parts.selected_rows,
            longest: OnceCell::new(),
        }
    }

    /// Lays the lines and the columns out again, in an order and a layout. The
    /// groups and their values stay as they are: nothing is computed again.
    pub fn lay_out(
        &mut self,
        engine: &Engine,
        order: &Order,
        layout: &Layout,
    ) -> Result<(), Error> {
        let (row_levels, column_levels) = self.levels.split_at(self.row_levels);
        let (_, row_ranks) = engine.levels(row_levels)?;
        let (_, column_ranks) = engine.levels(column_levels)?;
        let row_ranks = with_absent(&self.absent_rows, &row_ranks);
        let column_ranks = with_absent(&self.absent_columns, &column_ranks);
        let row_keys = self.keys(engine, &order.rows, Axis::Rows)?;
        let column_keys = self.keys(engine, &order.columns, Axis::Columns)?;
        let rows = Siblings::of_axis(&row_ranks, &order.rows, row_keys.as_deref());
        let columns = Siblings::of_axis(&column_ranks, &order.columns, column_keys.as_deref());
        let rows = Children::new(&self.rows, rows);
        let mut lines = match layout.form {
            Form::Compact | Form::Outline => rows.parents_first(),
            Form::Tabular => rows.parents_last(),
        };
        // A group keeps its line without its subtotal, except in tabular form,
        // where its label stands on the line of its first member.
        let group_lines = layout.form != Form::Tabular;
        lines.retain(|&node| {
            let depth = self.rows.nodes[node as usize].depth as usize;
            (group_lines && depth > 0)
                || layout.rows.show(depth, self.row_levels)
                || self.absent_rows.is_leaf(node)
        });
        let mut column_nodes = Children::new(&self.columns, columns).parents_last();
        column_nodes.retain(|&node| {
            let depth = self.columns.nodes[node as usize].depth as usize;
            layout.columns.show(depth, self.column_levels) || self.absent_columns.is_leaf(node)
        });
        self.lines = lines;
        self.column_nodes = column_nodes;
        self.layout = layout.clone();
        Ok(())
    }

    /// Key of each node of an axis: its value at the node of the other axis
    /// that the order names. `None` when no value ranks the axis, or when the
    /// table holds no such node or measure.
    fn keys(
        &self,
        engine: &Engine,
        order: &AxisOrder,
        axis: Axis,
    ) -> Result<Option<Vec<SortKey<'_>>>, Error> {
        let Some(values) = &order.values else {
            return Ok(None);
        };
        if values.measure >= self.states.len() {
            return Ok(None);
        }
        let (tree, other) = match axis {
            Axis::Rows => (&self.rows, Axis::Columns),
            Axis::Columns => (&self.columns, Axis::Rows),
        };
        let Some(target) = self.node_at(engine, other, &values.path) else {
            return Ok(None);
        };
        (0..tree.nodes.len() as u32)
            .map(|node| {
                let value = match axis {
                    Axis::Rows => self.node_value(node, target, values.measure),
                    Axis::Columns => self.node_value(target, node, values.measure),
                };
                engine.sort_key(values.measure, value)
            })
            .collect::<Result<Vec<_>, _>>()
            .map(Some)
    }

    /// Node of an axis at a path of values, `None` if the axis holds none.
    fn node_at(&self, engine: &Engine, axis: Axis, path: &[Option<String>]) -> Option<u32> {
        let nodes = &self.tree(axis).nodes;
        path.iter()
            .zip(1u32..)
            .try_fold(0, |parent, (value, depth)| {
                (0u32..).zip(nodes).find_map(|(id, node)| {
                    (node.depth == depth
                        && node.parent == parent
                        && self.label(engine, axis, id) == value.as_deref())
                    .then_some(id)
                })
            })
    }

    /// Tree of an axis.
    fn tree(&self, axis: Axis) -> &Tree {
        match axis {
            Axis::Rows => &self.rows,
            Axis::Columns => &self.columns,
        }
    }

    /// Were the periods without a row of an axis too many to be added
    /// (`MOST_ABSENT`)?
    pub fn unfilled(&self) -> bool {
        self.absent_rows.overflow || self.absent_columns.overflow
    }

    /// Position of a column of values, named by the values of the levels of
    /// its node and by its measure, in the layout of the table; measure 0 names
    /// the column of a node in a table without measures. `None` when the table
    /// does not show it: a node the filter left out, a total not shown, a
    /// measure it does not have.
    pub fn column_at(
        &self,
        engine: &Engine,
        path: &[Option<String>],
        measure: usize,
    ) -> Option<usize> {
        if measure >= self.slots {
            return None;
        }
        let node = self.node_at(engine, Axis::Columns, path)?;
        let group = self.column_nodes.iter().position(|&shown| shown == node)?;
        Some(group * self.slots + measure)
    }

    /// Number of lines.
    pub fn line_count(&self) -> usize {
        self.lines.len()
    }

    /// Number of columns of values, the labels of the lines apart.
    pub fn column_count(&self) -> usize {
        self.column_nodes.len() * self.slots
    }

    /// Number of finest groups: the distinct combinations of the values of
    /// all the levels.
    pub fn finest_groups(&self) -> usize {
        self.finest_groups
    }

    /// Number of rows taken into account.
    pub fn selected_rows(&self) -> usize {
        self.selected_rows
    }

    /// Number of levels of the rows.
    pub fn row_levels(&self) -> usize {
        self.row_levels
    }

    /// Number of levels of the columns.
    pub fn column_levels(&self) -> usize {
        self.column_levels
    }

    /// Value of a node of an axis, other than its root, on its level.
    fn label<'a>(&'a self, engine: &'a Engine, axis: Axis, node: u32) -> Option<&'a str> {
        let (first_level, absent) = match axis {
            Axis::Rows => (0, &self.absent_rows),
            Axis::Columns => (self.row_levels, &self.absent_columns),
        };
        let held = &self.tree(axis).nodes[node as usize];
        let level = self.levels[first_level + held.depth as usize - 1];
        if absent.holds(node) {
            absent.label(engine, level, held)
        } else {
            engine.level_value(level, held.row)
        }
    }

    /// Value of a measure at a node of each axis: that of their group; of the
    /// period, for one without a row; empty when no row falls into both.
    fn node_value(&self, row: u32, column: u32, measure: usize) -> Value<'_> {
        if let Some(group) = self.groups.find(row, column) {
            return self.states[measure].value(group);
        }
        for (axis, absent, node) in [
            (Axis::Rows, &self.absent_rows, row),
            (Axis::Columns, &self.absent_columns, column),
        ] {
            if absent.holds(node) {
                let held = &self.tree(axis).nodes[node as usize];
                return absent.value(held, self.nothing[measure]);
            }
        }
        Value::Empty
    }

    /// Line `index`.
    ///
    /// # Panics
    ///
    /// If `index` is not a line of the table.
    pub fn line<'a>(&'a self, engine: &'a Engine, index: usize) -> Line<'a> {
        let node = self.lines[index];
        let depth = self.rows.nodes[node as usize].depth as usize;
        let label = match depth {
            0 => Label::Total,
            _ => Label::Value(self.label(engine, Axis::Rows, node)),
        };
        Line {
            depth,
            label,
            shared: self.shared_levels(index),
            absent: self.absent_rows.is_leaf(node),
        }
    }

    /// Number of levels line `index` shares with the previous one: the depth of
    /// the deepest node both come from.
    fn shared_levels(&self, index: usize) -> usize {
        let Some(previous) = index.checked_sub(1) else {
            return 0;
        };
        let nodes = &self.rows.nodes;
        let (mut line, mut other) = (self.lines[index], self.lines[previous]);
        while line != other {
            let (node, other_node) = (nodes[line as usize], nodes[other as usize]);
            if node.depth >= other_node.depth {
                line = node.parent;
            }
            if other_node.depth >= node.depth {
                other = other_node.parent;
            }
        }
        nodes[line as usize].depth as usize
    }

    /// Values of the levels of line `index`, the outermost first: those of its
    /// node and of its ancestors.
    ///
    /// # Panics
    ///
    /// If `index` is not a line of the table.
    pub fn line_path<'a>(&'a self, engine: &'a Engine, index: usize) -> Vec<Option<&'a str>> {
        let mut path = Vec::new();
        let mut id = self.lines[index];
        while self.rows.nodes[id as usize].depth > 0 {
            path.push(self.label(engine, Axis::Rows, id));
            id = self.rows.nodes[id as usize].parent;
        }
        path.reverse();
        path
    }

    /// Header of column `index`.
    ///
    /// # Panics
    ///
    /// If `index` is not a column of the table.
    pub fn header<'a>(&'a self, engine: &'a Engine, index: usize) -> Header<'a> {
        let node_id = self.column_nodes[index / self.slots];
        let mut path = Vec::new();
        let mut id = node_id;
        while self.columns.nodes[id as usize].depth > 0 {
            path.push((id, self.label(engine, Axis::Columns, id)));
            id = self.columns.nodes[id as usize].parent;
        }
        path.reverse();
        Header {
            node: node_id,
            total: path.len() < self.column_levels && !self.absent_columns.is_leaf(node_id),
            path,
            measure: (!self.states.is_empty()).then_some(index % self.slots),
            absent: self.absent_columns.is_leaf(node_id),
        }
    }

    /// Lengths of the texts of each column of values, as the table is laid out:
    /// its values on the lines shown, and its header on the last level of the
    /// columns (`TextLengths`). A NULL counts `null_length` characters and a
    /// total `total_length`, as the page writes them, an empty cell none.
    ///
    /// The values are read once per table, by node of the columns and depth of
    /// the rows (`longest_values`): a layout shows the values of the lines of
    /// some depths, so that each layout only combines those of its depths.
    pub fn text_lengths(
        &self,
        engine: &Engine,
        null_length: usize,
        total_length: usize,
    ) -> Vec<TextLengths> {
        let longest = self.longest.get_or_init(|| self.longest_values(engine));
        let depths = self.row_levels + 1;
        let shown: Vec<usize> = (0..depths)
            .filter(|&depth| self.layout.rows.show(depth, self.row_levels))
            .collect();
        let mut lengths = vec![TextLengths::default(); self.column_count()];
        for (position, &node_id) in self.column_nodes.iter().enumerate() {
            let node = self.columns.nodes[node_id as usize];
            let depth = node.depth as usize;
            let label = if self.absent_columns.is_leaf(node_id) || depth == self.column_levels {
                match depth {
                    0 => 0,
                    _ => self
                        .label(engine, Axis::Columns, node_id)
                        .map_or(null_length, |text| text.chars().count()),
                }
            } else {
                total_length
            };
            let first = position * self.slots;
            let columns = lengths[first..first + self.slots].iter_mut();
            for (measure, column) in columns.enumerate() {
                column.label = label;
                if let Some(longest) = longest.get(measure) {
                    let node = &longest[node_id as usize * depths..][..depths];
                    column.values = shown
                        .iter()
                        .map(|&depth| node[depth])
                        .chain(self.absent_length(engine, node_id, measure))
                        .fold(Longest::default(), Longest::max)
                        .length(null_length);
                }
            }
        }
        lengths
    }

    /// Longest text of the values of a measure in the cells of a column that
    /// come from periods without a row: those of the column itself, or those of
    /// the lines, one level showing one value.
    fn absent_length(
        &self,
        engine: &Engine,
        column: u32,
        measure: usize,
    ) -> impl Iterator<Item = Longest> {
        let of = |value: Value| Longest {
            text: value.text(engine).map_or(0, |text| text.chars().count()),
            null: matches!(value, Value::Null),
        };
        let lines = self.absent_rows.first_of_levels(&self.rows);
        let own = self.absent_columns.holds(column).then_some(0);
        lines
            .into_iter()
            .chain(own)
            .map(move |row| of(self.node_value(row, column, measure)))
    }

    /// Longest text of the values of each measure, for each node of the columns
    /// and each depth of the rows, at `node * (row_levels + 1) + depth`: every
    /// group is read once.
    fn longest_values(&self, engine: &Engine) -> Vec<Vec<Longest>> {
        let depths = self.row_levels as u32 + 1;
        let cells: Vec<(u32, u32)> = (0u32..)
            .zip(self.groups.pairs())
            .map(|(group, &(row, column))| {
                let depth = self.rows.nodes[row as usize].depth;
                (group, column * depths + depth)
            })
            .collect();
        let sets = self.columns.nodes.len() * depths as usize;
        self.states
            .iter()
            .map(|state| state.longest(engine, &cells, sets))
            .collect()
    }

    /// Value of the cell of line `line` and column `column`: empty on the line
    /// of a group whose subtotal is not shown.
    ///
    /// # Panics
    ///
    /// If the line or the column is not in the table.
    pub fn value(&self, line: usize, column: usize) -> Value<'_> {
        let row_node = self.lines[line];
        let depth = self.rows.nodes[row_node as usize].depth as usize;
        if !self.layout.rows.show(depth, self.row_levels) && !self.absent_rows.is_leaf(row_node) {
            return Value::Empty;
        }
        let measure = column % self.slots;
        if measure >= self.states.len() {
            return Value::Empty;
        }
        self.node_value(row_node, self.column_nodes[column / self.slots], measure)
    }
}
