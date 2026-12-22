//! Data shown as a table, key figures, a chart or options side by side.
//!
//! Whoever asks for a view chooses its shape: the kind, a title, where the
//! rows are in some JSON and which fields to show. The values are read from
//! that JSON here. A model asking for a view can therefore pick a chart, but
//! it cannot put a number into it.
//!
//! Nothing in this module knows about the assistant: it takes a request and
//! a JSON text and returns rows of text, ready for any renderer.

use crate::{builder, metric::Goal};
use serde::{Deserialize, Serialize};
use serde_json::Value;

/// The most rows and columns a view holds; more are cut off. A line or a
/// metric keeps the last rows, every other view the first.
pub const MAX_ROWS: usize = 50;
pub const MAX_COLUMNS: usize = 6;
const MAX_TEXT: usize = 200;

/// What to show and where to read it from.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Show {
    /// "auto", "table", "figures", "bar", "line", "metric" or "compare".
    pub kind: String,
    pub title: String,
    /// A JSON pointer to the rows: an array of objects, or one object.
    /// Empty for the top of the document.
    #[serde(default)]
    pub rows: String,
    /// The fields to show, by name; `a/b` reaches into a nested object. A
    /// chart takes two: the label, then the number. A comparison takes the
    /// option's name, then what to compare.
    pub columns: Vec<String>,
    /// A comparison of rows out of more: their places in the rows, from 0.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub pick: Vec<usize>,
    /// Optional target for a metric's latest value.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub goal: Option<Goal>,
}

/// Why a selection does not fit the data. Holds field names, never values.
#[derive(Debug)]
pub(crate) struct Misfit {
    pub message: &'static str,
    /// The requested field or pointer that caused it.
    pub name: Option<String>,
    /// What the data offers instead.
    pub available: Vec<String>,
}

impl From<&'static str> for Misfit {
    fn from(message: &'static str) -> Self {
        Self {
            message,
            name: None,
            available: vec![],
        }
    }
}

impl Show {
    /// Bind an existing selection to fresh JSON. No field discovery on refresh.
    /// Builder views omit icons that might depend on unselected sibling fields.
    pub fn render(&self, data: &Value) -> Result<View, &'static str> {
        let mut view = project(self, data).map_err(|e| e.message)?;
        view.icons.clear();
        Ok(view)
    }
}

/// A view ready to draw. Every cell is text read from the data.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct View {
    pub kind: String,
    pub title: String,
    /// One heading per column, made from the field's name.
    pub columns: Vec<String>,
    pub rows: Vec<Vec<String>>,
    /// Rows the data held past [`MAX_ROWS`], not shown.
    #[serde(default)]
    pub more: usize,
    /// Key figures only: an Oxidt icon name per column, such as
    /// "thermometer", or "" for none. Picked here from the field and its
    /// value, so every renderer shows the same.
    #[serde(default)]
    pub icons: Vec<String>,
    /// Optional target for a metric's latest value.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub goal: Option<Goal>,
}

pub(crate) fn number(text: &str) -> Option<f64> {
    text.parse::<f64>().ok().filter(|n| n.is_finite())
}

pub(crate) fn empty_view(show: &Show) -> Result<View, &'static str> {
    let kind = match show.kind.as_str() {
        "auto" | "table" => "table",
        "figures" => "figures",
        "bar" => "bar",
        "line" => "line",
        "metric" => "metric",
        "compare" => "compare",
        _ => return Err("kind must be auto, table, figures, bar, line, metric or compare"),
    };
    if let Some(goal) = show.goal
        && (kind != "metric" || !goal.value().is_finite())
    {
        return Err("A goal requires a metric and a finite target");
    }
    if kind == "metric" && !(1..=2).contains(&show.columns.len()) {
        return Err("Pick a number, optionally preceded by a time label");
    }
    let chart = matches!(kind, "bar" | "line");
    if show.columns.is_empty() || show.columns.len() > MAX_COLUMNS {
        return Err("Name one to six columns");
    }
    if chart && show.columns.len() != 2 {
        return Err("A chart takes two columns: the label, then the number");
    }
    if kind == "compare" && show.columns.len() < 2 {
        return Err("A comparison takes the option's name, then what to compare");
    }
    let title: String = show.title.split_whitespace().collect::<Vec<_>>().join(" ");
    Ok(View {
        kind: kind.into(),
        title: title.chars().take(80).collect(),
        columns: show.columns.iter().map(|column| heading(column)).collect(),
        rows: vec![],
        more: 0,
        icons: vec![],
        goal: show.goal,
    })
}

const NOT_NUMBERS: &str = "The second column of a chart must hold numbers";
const NOT_READINGS: &str = "The last metric field must hold numbers";

/// An error carries the place of the column at fault.
pub(crate) fn project_row(show: &Show, item: &Value) -> Result<Vec<String>, (usize, &'static str)> {
    let mut cells = Vec::new();
    for (at, column) in show.columns.iter().enumerate() {
        let value = item
            .pointer(&format!("/{column}"))
            .ok_or((at, "A column names a field the rows do not have"))?;
        cells.push(text(value).ok_or((
            at,
            "A column holds a group of fields: name one inside it, such as \"price/total\"",
        ))?);
    }
    if matches!(show.kind.as_str(), "line" | "bar") && number(&cells[1]).is_none() {
        return Err((1, NOT_NUMBERS));
    }
    if show.kind == "metric" && cells.last().and_then(|v| number(v)).is_none() {
        return Err((cells.len() - 1, NOT_READINGS));
    }
    Ok(cells)
}

/// Build the view `show` asks for from the JSON text `source`.
pub fn view(show: &Show, source: &str) -> Result<View, &'static str> {
    let document: Value = serde_json::from_str(source).map_err(|_| "The result is not JSON")?;
    project(show, &document).map_err(|e| e.message)
}

pub(crate) fn project(show: &Show, document: &Value) -> Result<View, Misfit> {
    let wrong_rows = |message| Misfit {
        message,
        name: Some(show.rows.clone()),
        available: builder::row_groups(document),
    };
    let mut result = empty_view(show)?;
    let kind = show.kind.as_str();
    let found = document
        .pointer(&show.rows)
        .ok_or_else(|| wrong_rows("rows does not point at anything in the result"))?;
    let items: Vec<&Value> = match found {
        Value::Array(items) => items.iter().collect(),
        object @ Value::Object(_) => vec![object],
        _ => {
            return Err(wrong_rows(
                "rows must point at an array of objects, or at one object",
            ));
        }
    };
    let items = if show.pick.is_empty() {
        items
    } else {
        if kind != "compare" {
            return Err("Only a comparison picks rows".into());
        }
        show.pick
            .iter()
            .map(|&at| items.get(at).copied())
            .collect::<Option<Vec<_>>>()
            .ok_or("pick names a row the result does not have")?
    };
    if kind == "compare" && !(2..=4).contains(&items.len()) {
        return Err(
            "A comparison takes two to four options: name them with pick, their places in rows from 0".into(),
        );
    }
    if kind == "metric" && found.is_object() && show.columns.len() != 1 {
        return Err("Pick one numeric field for a single reading".into());
    }
    let keep = if kind == "figures" { 1 } else { MAX_ROWS };
    let hidden = items.len().saturating_sub(keep);
    if !matches!(kind, "figures" | "metric") {
        result.more = hidden;
    }
    // Lines and metrics are ordered oldest to newest. Keep the latest window.
    let start = if matches!(kind, "line" | "metric") {
        hidden
    } else {
        0
    };
    for item in items[start..].iter().take(keep) {
        let cells = project_row(show, item).map_err(|(at, message)| Misfit {
            message,
            name: show.columns.get(at).cloned(),
            available: builder::fields(
                document,
                &show.rows,
                matches!(message, NOT_NUMBERS | NOT_READINGS),
            ),
        })?;
        if kind == "figures" {
            result.icons = show
                .columns
                .iter()
                .zip(&cells)
                .map(|(column, cell)| icon(column, item, cell).to_owned())
                .collect();
        }
        result.rows.push(cells);
    }
    if result.rows.is_empty() {
        return Err("There are no rows to show".into());
    }
    if kind == "auto" {
        result.kind = automatic_kind(show, &result).into();
    }
    Ok(result)
}

/// Infer presentation only after projection. Never discover fields by walking the source.
fn automatic_kind(show: &Show, view: &View) -> &'static str {
    if view.more > 0 {
        return "table";
    }
    if view.rows.len() == 1 {
        return if view.rows[0].iter().all(|v| number(v).is_some()) {
            "figures"
        } else {
            "table"
        };
    }
    let mut labels = std::collections::HashSet::new();
    if show.columns.len() != 2
        || !view
            .rows
            .iter()
            .all(|r| !r[0].is_empty() && labels.insert(&r[0]) && number(&r[1]).is_some())
    {
        return "table";
    }
    match show.columns[0]
        .rsplit('/')
        .next()
        .unwrap()
        .to_ascii_lowercase()
        .as_str()
    {
        "time" | "timestamp" | "date" | "hour" | "day" | "week" | "month" | "year" => "line",
        _ => "bar",
    }
}

/// The icon for a key figure, by its field's name; a weather condition by
/// the row's own `icon`, as Bright Sky gives it, else by the condition.
fn icon(column: &str, item: &Value, cell: &str) -> &'static str {
    let field = column.rsplit('/').next().unwrap_or(column).to_lowercase();
    if field.contains("temperature") {
        return "thermometer";
    }
    if field.starts_with("wind") {
        return "wind";
    }
    if field.starts_with("rain") || field.starts_with("precipitation") {
        return "droplets";
    }
    if matches!(field.as_str(), "station" | "place" | "location") {
        return "map-pin";
    }
    if field != "condition" {
        return "";
    }
    match item["icon"].as_str().unwrap_or(cell) {
        "clear-day" => "sun",
        "clear-night" => "moon",
        "partly-cloudy-day" => "cloud-sun",
        "partly-cloudy-night" => "cloud-moon",
        "cloudy" => "cloud",
        "fog" => "cloud-fog",
        "wind" => "wind",
        "rain" => "cloud-rain",
        "sleet" | "snow" => "cloud-snow",
        "hail" => "cloud-hail",
        "thunderstorm" => "cloud-lightning",
        // "dry" says nothing about sun or cloud.
        _ => "",
    }
}

/// A cell as people read it: a list of plain values joined with commas.
/// `None` for an object, or a list holding one, which no cell can show.
fn text(value: &Value) -> Option<String> {
    let text = match value {
        Value::Null => String::new(),
        Value::String(text) => text.clone(),
        Value::Array(values) => values
            .iter()
            .map(|value| match value {
                Value::Array(_) | Value::Object(_) => None,
                plain => text(plain),
            })
            .collect::<Option<Vec<_>>>()?
            .join(", "),
        Value::Object(_) => return None,
        other => other.to_string(),
    };
    Some(text.chars().take(MAX_TEXT).collect())
}

/// "amount/total_net" reads "Total net".
pub(crate) fn heading(column: &str) -> String {
    let name = column
        .rsplit('/')
        .next()
        .unwrap_or(column)
        .replace('_', " ");
    let mut letters = name.chars();
    letters
        .next()
        .map(|first| first.to_uppercase().chain(letters).collect())
        .unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    const SALES: &str = r#"{"months":[{"month":"Jan","sum":{"total_net":120.5},"note":"<b>x</b>"},
        {"month":"Feb","sum":{"total_net":80},"note":null}]}"#;

    fn show(kind: &str, columns: &[&str]) -> Show {
        Show {
            kind: kind.into(),
            title: "  Sales\n per month ".into(),
            rows: "/months".into(),
            columns: columns.iter().map(|column| (*column).to_owned()).collect(),
            pick: vec![],
            goal: None,
        }
    }

    #[test]
    fn a_view_takes_its_values_from_the_data_and_its_shape_from_the_request() {
        let chart = view(&show("bar", &["month", "sum/total_net"]), SALES).unwrap();
        assert_eq!(chart.title, "Sales per month");
        assert_eq!(chart.columns, ["Month", "Total net"]);
        assert_eq!(chart.rows, [["Jan", "120.5"], ["Feb", "80"]]);

        let table = view(&show("table", &["month", "note"]), SALES).unwrap();
        assert_eq!(table.rows[0][1], "<b>x</b>");
        assert_eq!(table.rows[1][1], "");
        // Key figures read one object.
        let figures = view(&show("figures", &["month", "sum/total_net"]), SALES).unwrap();
        assert_eq!(figures.rows, [["Jan", "120.5"]]);
        assert_eq!((table.more, figures.more), (0, 0));
    }

    #[test]
    fn key_figures_carry_an_icon_each_from_field_and_value() {
        let weather = r#"{"temperature":0.1,"condition":"fog","icon":"partly-cloudy-night",
            "wind_speed":5,"rain_10_minutes":0,"station":"Buchenbach","measured_at":"x"}"#;
        let mut figures = show(
            "figures",
            &[
                "temperature",
                "condition",
                "wind_speed",
                "rain_10_minutes",
                "station",
                "measured_at",
            ],
        );
        figures.rows = String::new();
        let drawn = view(&figures, weather).unwrap();
        assert_eq!(
            drawn.icons,
            [
                "thermometer",
                "cloud-moon",
                "wind",
                "droplets",
                "map-pin",
                ""
            ]
        );
        let foggy = view(
            &figures,
            &weather.replace(r#""icon":"partly-cloudy-night","#, ""),
        )
        .unwrap();
        assert_eq!(foggy.icons[1], "cloud-fog");
        assert!(
            view(&show("table", &["month"]), SALES)
                .unwrap()
                .icons
                .is_empty()
        );
    }

    fn five_rows() -> String {
        let months: Vec<_> = ["a", "b", "c", "d", "e"]
            .iter()
            .map(|m| serde_json::json!({ "month": m }))
            .collect();
        serde_json::json!({ "months": months }).to_string()
    }

    #[test]
    fn a_comparison_takes_two_to_four_options() {
        let compare = view(&show("compare", &["month", "sum/total_net", "note"]), SALES).unwrap();
        assert_eq!(compare.kind, "compare");
        assert_eq!(compare.rows[0], ["Jan", "120.5", "<b>x</b>"]);
        let refused =
            |columns: &[&str], source: &str| view(&show("compare", columns), source).unwrap_err();
        assert!(refused(&["month"], SALES).contains("option's name"));
        let one = r#"{"months":[{"month":"Jan"}]}"#;
        assert!(refused(&["month", "month"], one).contains("two to four"));
        let mut picked = show("compare", &["month", "month"]);
        picked.pick = vec![4, 0];
        let drawn = view(&picked, &five_rows()).unwrap();
        assert_eq!(drawn.rows, [["e", "e"], ["a", "a"]]);
        picked.pick = vec![0, 9];
        assert!(
            view(&picked, &five_rows())
                .unwrap_err()
                .contains("does not have")
        );
        let mut table = show("table", &["month"]);
        table.pick = vec![0];
        assert!(
            view(&table, SALES)
                .unwrap_err()
                .contains("Only a comparison")
        );
        let five = format!(r#"{{"months":[{}]}}"#, [r#"{"month":"x"}"#; 5].join(","));
        assert!(refused(&["month", "month"], &five).contains("two to four"));
    }

    #[test]
    fn rows_past_the_most_are_counted_and_lists_read_as_words() {
        let many: Vec<_> = (0..MAX_ROWS + 7)
            .map(|n| serde_json::json!({"n": n, "tags": ["a", 1, true]}))
            .collect();
        let source = serde_json::json!({"months": many}).to_string();
        let table = view(&show("table", &["n", "tags"]), &source).unwrap();
        assert_eq!((table.rows.len(), table.more), (MAX_ROWS, 7));
        assert_eq!(table.rows[0][1], "a, 1, true");
        // A group of fields is refused with what to name instead.
        let nested = view(&show("table", &["sum"]), SALES).unwrap_err();
        assert!(nested.contains("price/total"));
    }

    #[test]
    fn a_view_that_does_not_fit_the_data_is_refused() {
        let refused = |show: Show, source: &str| view(&show, source).unwrap_err();
        assert!(refused(show("pie", &["month"]), SALES).contains("kind"));
        assert!(refused(show("bar", &["month"]), SALES).contains("two columns"));
        assert!(refused(show("bar", &["month", "note"]), SALES).contains("numbers"));
        assert!(refused(show("table", &["missing"]), SALES).contains("do not have"));
        assert!(refused(show("table", &["month"]), "not json").contains("not JSON"));
        assert!(refused(show("table", &["month"]), r#"{"months":[]}"#).contains("no rows"));
        let mut elsewhere = show("table", &["month"]);
        elsewhere.rows = "/weeks".into();
        assert!(refused(elsewhere, SALES).contains("does not point"));
    }
}
