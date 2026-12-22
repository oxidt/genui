use super::format_with;
use crate::{icons, layout, view::View};
use ::dioxus::prelude::*;

/// A static view or the current snapshot of a live view. `format_cell`
/// receives the column heading and the text of each cell, so the app can show
/// a price and a date differently.
#[component]
pub fn ViewCard(
    mut view: View,
    format_cell: Option<Callback<(String, String), String>>,
    translate: Option<Callback<String, String>>,
) -> Element {
    let (values, most) = layout::prepare(&mut view);
    let cell = |column: &str, text: &str| match format_cell {
        Some(format) => format.call((column.into(), text.into())),
        None => text.into(),
    };
    let shown = layout::format_rows(&view, cell);
    let content = match view.kind.as_str() {
        "metric" => {
            let m = layout::metric_display(&view, &shown, cell).unwrap();
            let field = view.columns.last().unwrap();
            rsx! {
                div { class: "flex items-center justify-between gap-3",
                    div { class: "min-w-0",
                        p { class: "text-xs text-base-content/60 truncate",
                            if !view.title.eq_ignore_ascii_case(field) {
                                "{field}"
                                if view.columns.len() == 2 { " · " }
                            }
                            if view.columns.len() == 2 {
                                {shown.last().unwrap()[0].clone()}
                            }
                        }
                        p { class: "text-3xl font-semibold tabular-nums {m.color}", "{m.value}" }
                    }
                    if !m.points.is_empty() {
                        svg { view_box: "0 0 320 108", class: "w-2/5 {m.color}", role: "img", "aria-label": "{field} trend",
                            polyline { points: m.points, fill: "none", stroke: "currentColor", stroke_width: "6", stroke_linecap: "round", stroke_linejoin: "round" }
                        }
                    }
                }
                if !m.comparison.is_empty() {
                    p { class: "mt-1 text-xs tabular-nums", "{m.comparison}" }
                }
                if !m.status.is_empty() {
                    p { class: "mt-1 text-xs font-medium {m.color}", "{m.status}" }
                }
            }
        }
        "figures" => rsx! {
            dl { class: "flex flex-wrap gap-x-8 gap-y-3",
                for (i, column) in view.columns.iter().enumerate() {
                    div {
                        dd { class: "flex items-center gap-1.5 text-2xl font-semibold",
                            if let Some(body) = view.icons.get(i).and_then(|name| icons::figure(name)) {
                                // Only static Oxidt paths from the crate's allowlist.
                                svg {
                                    class: "text-base-content/50",
                                    width: "18",
                                    height: "18",
                                    view_box: "0 0 20 20",
                                    "aria-hidden": "true",
                                    dangerous_inner_html: body,
                                }
                            }
                            {shown[0][i].clone()}
                        }
                        dt { class: "text-xs text-base-content/60", "{column}" }
                    }
                }
            }
        },
        "compare" => rsx! {
            div { class: "overflow-x-auto",
                table { class: "table table-sm",
                    thead {
                        tr {
                            td {}
                            for row in &shown {
                                th { class: "font-semibold", "{row[0]}" }
                            }
                        }
                    }
                    tbody {
                        for (i, column) in view.columns.iter().enumerate().skip(1) {
                            tr {
                                th { class: "font-normal text-base-content/60", "{column}" }
                                for row in &shown {
                                    td { "{row[i]}" }
                                }
                            }
                        }
                    }
                }
            }
        },
        "bar" => rsx! {
            ul { class: "space-y-1.5",
                for (row, value) in shown.iter().zip(values) {
                    li {
                        class: "grid grid-cols-[minmax(0,8rem)_1fr_auto] items-center gap-3",
                        title: "{row[0]}: {row[1]}",
                        span { class: "truncate text-base-content/70", "{row[0]}" }
                        span { class: "h-2.5",
                            span {
                                class: if value < 0.0 { "block h-full rounded-r bg-error/70" } else { "block h-full rounded-r bg-base-content/70" },
                                style: layout::bar_width(value, most),
                            }
                        }
                        span { class: "tabular-nums", "{row[1]}" }
                    }
                }
            }
        },
        "line" => {
            let (points, dots) = layout::line_points(&values);
            let label = |row: &[String]| format!("{}: {}", row[0], row[1]);
            rsx! {
                svg {
                    view_box: "0 0 320 108",
                    class: "w-full",
                    role: "img",
                    "aria-label": "{view.title}",
                    line {
                        x1: 8,
                        x2: 312,
                        y1: 100,
                        y2: 100,
                        stroke: "currentColor",
                        stroke_opacity: "0.15",
                    }
                    polyline {
                        points,
                        fill: "none",
                        stroke: "currentColor",
                        stroke_width: "2",
                        stroke_linejoin: "round",
                        stroke_linecap: "round",
                    }
                    for ((row, value), (x, y)) in shown.iter().zip(&values).zip(dots) {
                        circle {
                            "data-value": "{value}",
                            cx: "{x:.1}",
                            cy: "{y:.1}",
                            r: 4,
                            fill: "currentColor",
                            stroke: "var(--color-base-100)",
                            stroke_width: "2",
                            title { {label(row)} }
                        }
                    }
                }
                p { class: "mt-1 flex justify-between text-xs text-base-content/60",
                    span { {label(&shown[0])} }
                    if let Some(last) = shown.last() {
                        span { {label(last)} }
                    }
                }
            }
        }
        _ => rsx! {
            div { class: "overflow-x-auto",
                table { class: "table table-sm",
                    thead {
                        tr {
                            for column in &view.columns {
                                th { "{column}" }
                            }
                        }
                    }
                    tbody {
                        for (row, source) in shown.iter().zip(&view.rows) {
                            tr {
                                for (text, source) in row.iter().zip(source) {
                                    td { "data-value": layout::raw(source, text), "{text}" }
                                }
                            }
                        }
                    }
                }
            }
        },
    };
    rsx! {
        figure { "data-genui": "{view.kind}", class: "max-w-xl rounded-xl border border-base-300 bg-base-100 p-4 text-sm",
            figcaption { class: "mb-3 font-medium", "{view.title}" }
            if matches!(view.kind.as_str(), "line" | "bar") {
                p { class: "mb-2 text-xs text-base-content/60", "{view.columns[1]}" }
            }
            if matches!(view.kind.as_str(), "table" | "line" | "bar") {
                div { "data-genui-tools": "" }
            }
            {content}
            if view.more > 0 {
                p { class: "mt-2 text-xs text-base-content/60",
                    {
                        format_with(translate, "{count} more not shown")
                            .replace("{count}", &view.more.to_string())
                    }
                }
            }
        }
    }
}

/// Render a bound layout with the same formatting as standalone views.
#[component]
pub fn CompositionCard(
    composition: crate::composition::Composition,
    format_cell: Option<Callback<(String, String), String>>,
    translate: Option<Callback<String, String>>,
) -> Element {
    use crate::composition::{Composition, Node};
    let (class, title, children) = match composition.0 {
        Node::View(view) => return rsx! { ViewCard { view, format_cell, translate } },
        Node::Card { title, children } => (
            "grid min-w-0 gap-3 rounded-xl border border-base-300 bg-base-100 p-4",
            Some(title),
            children,
        ),
        Node::Row(children) => (
            "flex min-w-0 flex-wrap gap-3 [&>*]:min-w-0 [&>*]:flex-[1_1_10rem]",
            None,
            children,
        ),
        Node::Stack(children) => ("flex min-w-0 flex-col gap-3", None, children),
        Node::Grid(children) => (
            "grid min-w-0 grid-cols-[repeat(auto-fit,minmax(min(100%,12rem),1fr))] gap-3",
            None,
            children,
        ),
    };
    rsx! {
        div { "data-genui": "layout", class,
            if let Some(title) = title {
                h3 { class: "font-semibold", "{title}" }
            }
            for child in children {
                CompositionCard { composition: Composition(child), format_cell, translate }
            }
        }
    }
}
