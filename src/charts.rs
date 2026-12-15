//! Typed data supplied by the host, separate from model-selected table columns.
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Chart {
    /// Up to four series on a shared scale. Labels are equally spaced.
    Lines {
        title: String,
        unit: String,
        labels: Vec<String>,
        series: Vec<Series>,
    },
    /// Counts in display order, one per column in each band.
    Heatmap {
        title: String,
        labels: Vec<String>,
        bands: Vec<Band>,
    },
    /// Directed connections, grouped by source when displayed.
    Dependencies {
        title: String,
        edges: Vec<Dependency>,
    },
    /// Intervals in display order, relative to a common origin.
    Waterfall {
        title: String,
        duration_ns: u64,
        intervals: Vec<Interval>,
    },
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Series {
    pub label: String,
    /// A missing sample breaks the line.
    pub values: Vec<Option<f64>>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Band {
    pub label: String,
    pub counts: Vec<u32>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Dependency {
    pub source: String,
    pub target: String,
    pub metric: String,
    pub detail: String,
    pub highlighted: bool,
    pub selected: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Interval {
    pub label: String,
    pub detail: String,
    pub depth: usize,
    pub start_ns: u64,
    pub end_ns: u64,
    pub failed: bool,
}

impl Chart {
    /// Refuse inconsistent dimensions rather than truncating or misaligning data.
    pub fn valid(&self) -> bool {
        match self {
            Self::Lines { labels, series, .. } => {
                (1..=256).contains(&labels.len())
                    && (1..=4).contains(&series.len())
                    && series.iter().all(|s| {
                        s.values.len() == labels.len()
                            && s.values.iter().flatten().all(|v| v.is_finite())
                    })
                    && series.iter().any(|s| s.values.iter().any(Option::is_some))
            }
            Self::Heatmap { labels, bands, .. } => {
                (1..=256).contains(&labels.len())
                    && (1..=32).contains(&bands.len())
                    && bands.iter().all(|b| b.counts.len() == labels.len())
            }
            Self::Dependencies { edges, .. } => {
                (1..=32).contains(&edges.len())
                    && edges.iter().all(|edge| {
                        !edge.source.trim().is_empty() && !edge.target.trim().is_empty()
                    })
            }
            Self::Waterfall {
                duration_ns,
                intervals,
                ..
            } => {
                (1..=1024).contains(&intervals.len())
                    && intervals
                        .iter()
                        .all(|i| i.start_ns <= i.end_ns && i.end_ns <= *duration_ns)
            }
        }
    }
}
