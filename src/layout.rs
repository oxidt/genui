//! Layout and fallback rules used by both renderers.
use crate::view::{View, number};

pub(crate) fn prepare(view: &mut View) -> (Vec<f64>, f64) {
    let width = view.columns.len();
    let mut values = Vec::new();
    let fits = !view.rows.is_empty()
        && view.rows.iter().all(|row| row.len() == width)
        && match view.kind.as_str() {
            "figures" => view.rows.len() == 1,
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
