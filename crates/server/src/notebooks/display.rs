//! Display of a notebook and of its cells, saved with them: what the user
//! arranged, which changes nothing to the data (`docs/roadmaps/NOTEBOOK.md`,
//! decision 3).
//!
//! The page makes each display and sends it whole on each change; the server
//! stores it as JSON (`notebooks.display`, `notebook_cells.display`). The page
//! holds the defaults, used as long as none is saved, with the preferences of
//! the user (decision 39). The schema is documented in
//! `docs/guides/DEVELOPER.md`, section "Saved display".

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::editor_display::Panel;
use crate::grid_display::GridDisplay;
use crate::result_chart::ResultChart;

/// Display of a notebook.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub(crate) struct NotebookDisplay {
    /// Width of the column of the cells, in percent of the room.
    pub width_percent: u8,
    /// List of the cells, on the left; its size is a width.
    pub cells: Panel,
    /// Data explorer, on the right; its size is a width.
    pub explorer: Panel,
    /// Id of the active cell; `null`, or a cell no longer there: none.
    pub active_cell: Option<i64>,
    /// Position of the scroll of the page, in CSS pixels.
    pub scroll_top: f64,
}

/// What a cell shows.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
#[serde(rename_all = "snake_case")]
pub(crate) enum CellView {
    /// Its text alone.
    Code,
    /// Its text, and its result or its rendering.
    Both,
    /// Its result, or its rendering, alone.
    Result,
}

/// Display of a cell.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub(crate) struct CellDisplay {
    /// Is the cell folded, reduced to its header? What it shows once unfolded
    /// is `view`.
    #[serde(default)]
    pub folded: bool,
    /// What the cell shows.
    pub view: CellView,
    /// Height given to the SQL, in CSS pixels; `null`: that of its text,
    /// within its bounds.
    pub sql_height: Option<f64>,
    /// Height given to the grid, or to the chart, in CSS pixels; `null`: the
    /// rows of the preferences, or that of a chart.
    pub grid_height: Option<f64>,
    /// Display of the grid; `null` as long as none is saved.
    pub grid: Option<GridDisplay>,
    /// Chart: of a chart cell, or in place of the grid of a SQL cell when it
    /// is shown.
    #[serde(default)]
    pub chart: ResultChart,
}
