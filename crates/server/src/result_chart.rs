//! Chart of a result (`docs/roadmaps/ABSCISSE.md`, decisions 2 and 21), saved
//! with its tab: whether it takes the place of the grid, and what is changed
//! in it.
//!
//! The page proposes what to draw from the columns, and follows the
//! preferences for the rest: only what the user changed is here. A column is
//! named, so that the chart of a query whose columns changed keeps the
//! choices that still apply (`web/src/components/chart/result/`). The server
//! only checks the size of the document, documented in
//! `docs/guides/DEVELOPER.md`, section "Saved display".

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::chart_settings::{ChartValues, are_valid, is_color, is_short};

/// Most colors of series, and most fixed lines, in a chart.
const MAX_COLORS: usize = 1_000;
const MAX_REFERENCES: usize = 100;

/// Axis of a chart.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub(crate) enum ChartAxis {
    /// Axis of the values of X.
    X,
    /// Axis of the figures.
    Y,
}

/// Fixed line drawn at a value of an axis.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub(crate) struct ChartReference {
    /// Axis whose value it marks.
    pub axis: ChartAxis,
    /// The value, as typed.
    pub at: String,
    /// Its name, empty for none.
    pub label: String,
    /// Its color (`#217bf4`), empty for that of the theme.
    pub color: String,
}

/// Chart of a result.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(default)]
#[ts(export)]
pub(crate) struct ResultChart {
    /// Is it shown, in place of the grid?
    pub shown: bool,
    /// Are its settings open, beside it?
    pub settings_open: bool,
    /// Settings changed, by their name; the others follow the columns, then
    /// the preferences.
    pub values: ChartValues,
    /// Color chosen for a series, by its name.
    pub colors: BTreeMap<String, String>,
    /// Fixed lines.
    pub references: Vec<ChartReference>,
}

impl Default for ResultChart {
    fn default() -> Self {
        Self {
            shown: false,
            settings_open: true,
            values: ChartValues::new(),
            colors: BTreeMap::new(),
            references: Vec::new(),
        }
    }
}

impl ResultChart {
    /// Is the chart of a size that a page can send, with colors that can be
    /// read?
    pub(crate) fn is_valid(&self) -> bool {
        are_valid(&self.values)
            && self.colors.len() <= MAX_COLORS
            && self
                .colors
                .iter()
                .all(|(name, color)| is_short(name) && is_color(color))
            && self.references.len() <= MAX_REFERENCES
            && self.references.iter().all(|line| {
                is_short(&line.at)
                    && is_short(&line.label)
                    && (line.color.is_empty() || is_color(&line.color))
            })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::chart_settings::ChartValue;
    use serde_json::json;

    /// Chart read from JSON, as the page sends it.
    fn chart(value: serde_json::Value) -> ResultChart {
        serde_json::from_value(value).unwrap()
    }

    #[test]
    fn a_partial_document_takes_the_defaults() {
        let read = chart(json!({ "shown": true, "values": { "x": "month" } }));
        assert!(read.shown && read.settings_open && read.is_valid());
        assert_eq!(read.values["x"], ChartValue::Text("month".into()));
        assert_eq!(chart(json!({})), ResultChart::default());
    }

    #[test]
    fn refuses_what_is_no_color() {
        let line = |color: &str| {
            chart(json!({ "references": [
                { "axis": "y", "at": "1200", "label": "Goal", "color": color }
            ] }))
            .is_valid()
        };
        assert!(line("") && line("#217bf4") && !line("red"));
        assert!(chart(json!({ "colors": { "France": "#217bf4" } })).is_valid());
        assert!(!chart(json!({ "colors": { "France": "" } })).is_valid());
    }
}
