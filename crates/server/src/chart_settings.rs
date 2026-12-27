//! Settings of the charts of a user (`docs/roadmaps/ABSCISSE.md`, decisions
//! 21, 24 and 26): the value of each setting changed in the preferences, by
//! its name, and the palettes the user made.
//!
//! The page knows the settings, their defaults and what they draw
//! (`web/src/components/chart/settings/`): the server stores them as JSON
//! (`users.charts`) and only checks their size. A setting the page no longer
//! has is ignored there. The schema is documented in
//! `docs/guides/DEVELOPER.md`, section "Saved display".

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// Most settings, most items in one, and most characters of a text: a
/// setting is short, a column without an alias is named by its expression.
const MAX_VALUES: usize = 200;
const MAX_ITEMS: usize = 200;
const MAX_LENGTH: usize = 1_000;

/// Most characters of the text of a setting: the image of the units, written in
/// its own address (`docs/roadmaps/ABSCISSE-KINDS.md`, decision 5).
const MAX_TEXT_LENGTH: usize = 100_000;

/// Most palettes of a user, and longest name of one, in characters.
const MAX_PALETTES: usize = 100;
const MAX_NAME_LENGTH: usize = 50;

/// Most colors in a palette, without their shades (decision 24).
const MAX_COLORS: usize = 12;

/// Value of a setting of a chart.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(untagged)]
#[ts(export)]
pub(crate) enum ChartValue {
    /// Switch on or off.
    Flag(bool),
    /// Number.
    Number(f64),
    /// Choice, or text.
    Text(String),
    /// Several choices, or an order.
    List(Vec<String>),
}

/// Values of the settings of a chart, by their name; one left out has its
/// default.
pub(crate) type ChartValues = BTreeMap<String, ChartValue>;

/// Palette made by the user.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub(crate) struct ChartPalette {
    /// Identifier, made by the page: what a setting names.
    pub id: String,
    /// Name shown.
    pub name: String,
    /// Colors (`#217bf4`), each with its lighter shade then its darker one.
    pub colors: Vec<[String; 3]>,
}

/// Settings of the charts of a user.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, TS)]
#[serde(default)]
#[ts(export)]
pub(crate) struct ChartPreferences {
    /// Values of the settings, for every chart that does not change them.
    pub values: ChartValues,
    /// Palettes of the user, in their order on screen.
    pub palettes: Vec<ChartPalette>,
}

impl ChartPreferences {
    /// Are the settings of a size that a page can send, with palettes whose
    /// names and colors can be read?
    pub(crate) fn is_valid(&self) -> bool {
        are_valid(&self.values)
            && self.palettes.len() <= MAX_PALETTES
            && self.palettes.iter().all(ChartPalette::is_valid)
    }
}

impl ChartPalette {
    /// Has the palette a name, and colors only?
    fn is_valid(&self) -> bool {
        let is_name =
            |text: &str| !text.trim().is_empty() && text.chars().count() <= MAX_NAME_LENGTH;
        is_name(&self.id)
            && is_name(&self.name)
            && (1..=MAX_COLORS).contains(&self.colors.len())
            && self.colors.iter().flatten().all(|color| is_color(color))
    }
}

/// Are the values of the settings of a chart of a size that a page can send?
pub(crate) fn are_valid(values: &ChartValues) -> bool {
    values.len() <= MAX_VALUES
        && values.iter().all(|(name, value)| {
            is_short(name)
                && match value {
                    ChartValue::Flag(_) => true,
                    ChartValue::Number(number) => number.is_finite(),
                    ChartValue::Text(text) => text.chars().count() <= MAX_TEXT_LENGTH,
                    ChartValue::List(items) => {
                        items.len() <= MAX_ITEMS && items.iter().all(|item| is_short(item))
                    }
                }
        })
}

/// Is `text` of a length that a setting can have?
pub(crate) fn is_short(text: &str) -> bool {
    text.chars().count() <= MAX_LENGTH
}

/// Is `text` a color, `#217bf4`?
pub(crate) fn is_color(text: &str) -> bool {
    text.strip_prefix('#')
        .is_some_and(|digits| digits.len() == 6 && digits.bytes().all(|b| b.is_ascii_hexdigit()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    /// Preferences read from JSON, as the page sends them.
    fn preferences(value: serde_json::Value) -> ChartPreferences {
        serde_json::from_value(value).unwrap()
    }

    #[test]
    fn reads_each_kind_of_value() {
        let read = preferences(json!({
            "values": { "axes.y.grid": false, "line.width": 3, "palette": "metabase",
                        "pie.labelContent": ["name"] }
        }));
        assert_eq!(read.values["axes.y.grid"], ChartValue::Flag(false));
        assert_eq!(read.values["line.width"], ChartValue::Number(3.0));
        assert!(read.is_valid());
        assert_eq!(preferences(json!({})), ChartPreferences::default());
    }

    #[test]
    fn refuses_what_is_no_palette() {
        let palette = |name: &str, colors: serde_json::Value| {
            preferences(json!({ "palettes": [{ "id": "a", "name": name, "colors": colors }] }))
                .is_valid()
        };
        let color = json!(["#217bf4", "#85b6ff", "#004ba5"]);
        assert!(palette("Shop", json!([color])));
        assert!(!palette(" ", json!([color])));
        assert!(!palette("Shop", json!([])));
        assert!(!palette("Shop", json!(vec![color; 13])));
        assert!(!palette("Shop", json!([["red", "#85b6ff", "#004ba5"]])));
        assert!(!palette("Shop", json!([["#é1bf4", "#85b6ff", "#004ba5"]])));
    }

    #[test]
    fn refuses_values_too_long() {
        let of_length = |length| "a".repeat(length);
        let image = json!(of_length(MAX_TEXT_LENGTH));
        assert!(preferences(json!({ "values": { "unit.shape.image": image } })).is_valid());
        for value in [
            json!(of_length(MAX_TEXT_LENGTH + 1)),
            json!([of_length(MAX_LENGTH + 1)]),
        ] {
            assert!(!preferences(json!({ "values": { "axes.x.title": value } })).is_valid());
        }
    }
}
