use super::*;
use crate::charts::{Chart, Series};

/// The host supplies links for heatmap cells (column, band) and dependencies
/// (edge index in the original input, 0). The chart payload contains no URLs.
/// Return None for a read-only cell. Only same-site, absolute paths are accepted.
pub fn chart_card<'a>(
    cx: &'a Cx,
    chart: Chart,
    cell_link: impl Fn(usize, usize) -> Option<String> + Send + Sync + 'a,
) -> Child<'a> {
    if !chart.valid() {
        return Child::new(view! { <p>"No chart data"</p> });
    }
    let link = move |column, row| {
        cell_link(column, row).filter(|p| {
            p.starts_with('/')
                && !p.starts_with("//")
                && !p.contains('\\')
                && !p.chars().any(char::is_control)
        })
    };
    match chart {
        Chart::Lines {
            title,
            unit,
            labels,
            series,
        } => {
            let (low, high) = series
                .iter()
                .flat_map(|s| s.values.iter().flatten())
                .fold((0f64, 0f64), |(lo, hi), &v| (lo.min(v), hi.max(v)));
            let high = if high == low { 1.0 } else { high };
            let paths = series
                .iter()
                .map(|s| path(s, low, high))
                .collect::<Vec<_>>();
            Child::new(view! {
                <figure data-genui="lines">
                    <figcaption>(&title)</figcaption>
                    <div class="gu-key">
                        for (i, s) in series.iter().enumerate() {
                            <span data-series=(i)>(&s.label)</span>
                        }
                        <span>(&unit)</span>
                    </div>
                    <div class="gu-chart-area">
                        <div class="gu-scale">
                            <span>(number(high))</span>
                            <span>(number(high / 2.0 + low / 2.0))</span>
                            <span>(number(low))</span>
                        </div>
                        <div class="gu-lines">
                            <svg
                                viewBox="0 0 1000 200"
                                preserveAspectRatio="none"
                                aria-hidden="true"
                            >
                                for (i, d) in paths.iter().enumerate() {
                                    <path
                                        data-series=(i)
                                        d=(d)
                                        fill="none"
                                        stroke="currentColor"
                                        stroke-width="2.5"
                                        stroke-linecap="round"
                                        vector-effect="non-scaling-stroke"
                                    ></path>
                                }
                            </svg>
                            for (i, label) in labels.iter().enumerate() {
                                <button type="button" class="gu-probe">
                                    <span class="gu-tip">
                                        (label)
                                        for s in &series {
                                            (format!(
                                                " · {} {}",
                                                s.label,
                                                s.values[i].map_or_else(|| "—".into(), number),
                                            ))
                                        }
                                        " "
                                        (&unit)
                                    </span>
                                </button>
                            }
                        </div>
                    </div>
                    <div class="gu-ticks">
                        for (i, label) in labels.iter().enumerate() {
                            <span>
                                (if i == 0
                                    || i == labels.len() / 2
                                    || i + 1 == labels.len() {
                                    label.as_str()
                                } else {
                                    ""
                                })
                            </span>
                        }
                    </div>
                </figure>
            })
        }
        Chart::Heatmap {
            title,
            labels,
            bands,
        } => {
            let max = bands
                .iter()
                .flat_map(|b| &b.counts)
                .copied()
                .max()
                .unwrap_or_default();
            Child::new(view! {
                <figure data-genui="heatmap">
                    <figcaption>(&title)</figcaption>
                    <div class="gu-key">
                        "0"
                        <span class="gu-ramp"></span>
                        (max)
                    </div>
                    <div
                        class="gu-matrix"
                        style=(format!("--columns:{}", labels.len()))
                    >
                        for (row, b) in bands.iter().enumerate() {
                            <div class="gu-band">
                                <span>(&b.label)</span>
                                for (col, count) in b.counts.iter().enumerate() {
                                    if *count > 0 {
                                        <a
                                            href=(link(col, row))
                                            tabindex="0"
                                            style=(format!(
                                                "--level:{:.2}%",
                                                18.0 + 82.0 * (*count as f64 / max as f64).sqrt(),
                                            ))
                                        >
                                            <span class="gu-tip">
                                                (format!("{} · {} · {}", labels[col], b.label, count))
                                            </span>
                                        </a>
                                    } else {
                                        <i></i>
                                    }
                                }
                            </div>
                        }
                        <div class="gu-ticks">
                            for (i, label) in labels.iter().enumerate() {
                                <span>
                                    (if i == 0
                                        || (i % 6 == 0 && i + 3 < labels.len())
                                        || i + 1 == labels.len() {
                                        label.as_str()
                                    } else {
                                        ""
                                    })
                                </span>
                            }
                        </div>
                    </div>
                </figure>
            })
        }
        Chart::Dependencies { title, edges } => {
            // Keep each caller once and retain the original indices for drill-down.
            let mut groups: Vec<(String, Vec<usize>)> = Vec::new();
            for (index, edge) in edges.iter().enumerate() {
                if let Some((_, indices)) = groups.iter_mut().find(|(name, _)| *name == edge.source)
                {
                    indices.push(index);
                } else {
                    groups.push((edge.source.clone(), vec![index]));
                }
            }
            Child::new(view! {
                <figure data-genui="dependencies">
                    <figcaption>(&title)</figcaption>
                    for (source, indices) in &groups {
                        <div class="gu-fan">
                            <strong>(&source)</strong>
                            <ul>
                                for &i in indices {
                                    <li
                                        data-highlight=(edges[i].highlighted.then_some("true"))
                                    >
                                        <a
                                            href=(link(i, 0))
                                            aria-current=(edges[i].selected.then_some("true"))
                                        >
                                            <span class="sr-only">
                                                (source)
                                                " → "
                                            </span>
                                            <b>(&edges[i].target)</b>
                                            <span class="gu-metric">(&edges[i].metric)</span>
                                            <small>(&edges[i].detail)</small>
                                        </a>
                                    </li>
                                }
                            </ul>
                        </div>
                    }
                </figure>
            })
        }
        Chart::Waterfall {
            title,
            duration_ns,
            intervals,
        } => {
            let scale = 100.0 / duration_ns.max(1) as f64;
            Child::new(view! {
                <figure data-genui="waterfall">
                    <figcaption>(&title)</figcaption>
                    <div class="gu-run">
                        <span>"Operation"</span>
                        <span class="gu-range">
                            "0"
                            <span>(duration(duration_ns))</span>
                        </span>
                        <span>"Duration"</span>
                    </div>
                    for item in &intervals {
                        <details>
                            <summary
                                class="gu-run"
                                data-failed=(item.failed.then_some("true"))
                            >
                                <span
                                    style=(format!(
                                        "padding-inline-start:{}em",
                                        item.depth.min(6),
                                    ))
                                >
                                    (if item.failed { "✕ " } else { "" })
                                    (&item.label)
                                </span>
                                <span class="gu-lane">
                                    <i
                                        style=(format!(
                                            "left:{:.5}%;width:{:.5}%",
                                            item.start_ns as f64 * scale,
                                            (item.end_ns - item.start_ns) as f64 * scale,
                                        ))
                                    ></i>
                                </span>
                                <span>(duration(item.end_ns - item.start_ns))</span>
                            </summary>
                            <p>
                                (format!(
                                    "{} · {} – {}",
                                    item.label,
                                    duration(item.start_ns),
                                    duration(item.end_ns),
                                ))
                                if item.failed {
                                    " · Failed"
                                }
                                if !item.detail.is_empty() {
                                    " · "
                                    (&item.detail)
                                }
                            </p>
                        </details>
                    }
                </figure>
            })
        }
    }
}

fn number(n: f64) -> String {
    if n != 0.0 && !(0.0001..1e7).contains(&n.abs()) {
        format!("{n:.2e}")
    } else if n.abs() < 0.01 {
        n.to_string()
    } else {
        format!("{n:.2}")
            .trim_end_matches('0')
            .trim_end_matches('.')
            .into()
    }
}

fn duration(ns: u64) -> String {
    match ns {
        0..1000 => format!("{ns} ns"),
        1000..1_000_000 => format!("{} µs", number(ns as f64 / 1e3)),
        1_000_000..1_000_000_000 => format!("{} ms", number(ns as f64 / 1e6)),
        _ => format!("{} s", number(ns as f64 / 1e9)),
    }
}

// Align samples with the centers of the focusable columns. A zero-length
// round-capped segment makes an isolated sample visible on its own.
fn path(series: &Series, low: f64, high: f64) -> String {
    use std::fmt::Write;
    let mut path = String::new();
    let mut connected = false;
    let scale = high.abs().max(low.abs());
    for (i, value) in series.values.iter().enumerate() {
        if let Some(v) = value {
            let x = (i as f64 + 0.5) * 1000.0 / series.values.len() as f64;
            let y = 196.0 - 192.0 * ((v / scale - low / scale) / (high / scale - low / scale));
            let _ = write!(path, "{}{x:.2},{y:.2}", if connected { 'L' } else { 'M' });
            if !connected {
                path.push_str("h0");
            }
        }
        connected = value.is_some();
    }
    path
}
