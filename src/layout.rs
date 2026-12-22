//! Layout and fallback rules used by both renderers.
use crate::view::{View, number};

pub(crate) fn prepare(view: &mut View) -> (Vec<f64>, f64) {
    let width = view.columns.len();
    let mut values = Vec::new();
    let fits = !view.rows.is_empty()
        && view.rows.iter().all(|row| row.len() == width)
        && match view.kind.as_str() {
            "figures" => view.rows.len() == 1,
            "metric" => view.metric().is_some(),
            "compare" => width >= 2 && (2..=4).contains(&view.rows.len()),
            "line" | "bar" if width == 2 => {
                values = view.rows.iter().filter_map(|row| number(&row[1])).collect();
                values.len() == view.rows.len()
            }
            "table" => true,
            _ => false,
        };
    if !fits {
        view.kind = "table".into();
    }
    let most = values.iter().map(|n| n.abs()).fold(0.0, f64::max);
    (values, most)
}

pub(crate) fn bar_width(value: f64, most: f64) -> String {
    let fraction = if most > 0.0 { value.abs() / most } else { 0.0 };
    format!("width: {:.1}%", fraction * 100.0)
}

pub(crate) fn line_points(values: &[f64]) -> (String, Vec<(f64, f64)>) {
    let low = values.iter().copied().fold(f64::INFINITY, f64::min);
    let high = values.iter().copied().fold(f64::NEG_INFINITY, f64::max);
    let span = if high > low { high - low } else { 1.0 };
    let step = if values.len() > 1 {
        304.0 / (values.len() - 1) as f64
    } else {
        0.0
    };
    let at = |index: usize, value: f64| {
        (
            8.0 + step * index as f64,
            100.0 - (value - low) / span * 88.0,
        )
    };
    let mut points = String::new();
    let mut dots = Vec::with_capacity(values.len());
    for (i, &value) in values.iter().enumerate() {
        let (x, y) = at(i, value);
        points.push_str(&format!("{x:.1},{y:.1} "));
        dots.push((x, y));
    }
    (points, dots)
}

pub(crate) fn connection(service: &str, chat: &str) -> Option<(&'static str, String)> {
    let title = match service {
        "mail" => "Connect your mailbox",
        "calendar" => "Connect your calendar",
        _ => return None,
    };
    Some((
        title,
        format!("/connections?add={service}&account=new&chat={chat}#guide"),
    ))
}

pub(crate) struct MetricDisplay {
    pub value: String,
    pub comparison: String,
    pub points: String,
    pub status: String,
    pub color: &'static str,
}

/// Every cell as the app formats it, given the column heading and source text.
pub(crate) fn format_rows(view: &View, cell: impl Fn(&str, &str) -> String) -> Vec<Vec<String>> {
    let format = |row: &Vec<String>| {
        // A fallback table can hold rows of any length.
        let headings = view
            .columns
            .iter()
            .map(String::as_str)
            .chain(std::iter::repeat(""));
        headings
            .zip(row)
            .map(|(column, text)| cell(column, text))
            .collect()
    };
    view.rows.iter().map(format).collect()
}

/// The source text behind a formatted cell. The web script sorts and plots it.
pub(crate) fn raw<'a>(text: &'a str, shown: &str) -> Option<&'a str> {
    (text != shown).then_some(text)
}

/// `shown` holds the formatted rows. `cell` formats the target like its column.
pub(crate) fn metric_display(
    view: &View,
    shown: &[Vec<String>],
    cell: impl Fn(&str, &str) -> String,
) -> Option<MetricDisplay> {
    use crate::metric::Goal;
    let metric = view.metric()?;
    let current = *metric.values.last()?;
    let mut comparison = String::new();
    if let [.., previous, _] = shown {
        if let Some(delta) = metric.change {
            if delta != 0. && delta.abs() < 0.005 {
                comparison.push_str(&format!("{delta:+.2e}"));
            } else {
                let change = format!("{delta:+.2}");
                comparison.push_str(change.trim_end_matches('0').trim_end_matches('.'));
            }
        }
        if let Some(percent) = metric.percent {
            comparison.push_str(&format!(" ({percent:+.1}%)"));
        }
        comparison.push_str(" vs ");
        if previous.len() == 2 {
            comparison.push_str(&previous[0]);
            comparison.push_str(" · ");
        }
        comparison.push_str(previous.last()?);
    }
    let (status, color) = match view.goal {
        Some(goal) => {
            let (label, color) = if goal.met(current) {
                ("On target", "text-success")
            } else {
                ("Off target", "text-error")
            };
            let op = if matches!(goal, Goal::AtLeast(_)) {
                "≥"
            } else {
                "≤"
            };
            let target = cell(view.columns.last()?, &goal.value().to_string());
            (format!("{label} · {op} {target}"), color)
        }
        None => (String::new(), "text-base-content"),
    };
    // Scale before subtracting to avoid overflow on opposite finite extremes.
    let scale = metric.values.iter().map(|v| v.abs()).fold(1.0, f64::max);
    let normalized = metric.values.iter().map(|v| v / scale).collect::<Vec<_>>();
    Some(MetricDisplay {
        value: shown.last()?.last()?.clone(),
        points: if normalized.len() > 1 {
            line_points(&normalized).0
        } else {
            String::new()
        },
        comparison,
        status,
        color,
    })
}
