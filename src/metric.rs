//! A metric reads the last selected column in source order, oldest first.
use crate::view::{MAX_ROWS, View, number};
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Goal {
    AtLeast(f64),
    AtMost(f64),
}

impl Goal {
    pub fn value(self) -> f64 {
        match self {
            Self::AtLeast(n) | Self::AtMost(n) => n,
        }
    }

    pub fn met(self, current: f64) -> bool {
        match self {
            Self::AtLeast(n) => current >= n,
            Self::AtMost(n) => current <= n,
        }
    }
}

#[derive(Debug, PartialEq)]
pub struct Metric {
    pub values: Vec<f64>,
    pub change: Option<f64>,
    /// Relative to the magnitude of the previous reading. Undefined at zero.
    pub percent: Option<f64>,
}

impl View {
    /// Compute from the selected rows on each refresh. Never accept a supplied delta.
    pub fn metric(&self) -> Option<Metric> {
        let width = self.columns.len();
        if self.kind != "metric"
            || !(1..=2).contains(&width)
            || !(1..=MAX_ROWS).contains(&self.rows.len())
            || self.goal.is_some_and(|g| !g.value().is_finite())
        {
            return None;
        }
        let values = self
            .rows
            .iter()
            .map(|r| {
                if r.len() != width {
                    return None;
                }
                number(r.last()?)
            })
            .collect::<Option<Vec<_>>>()?;
        let (change, percent) = match values.as_slice() {
            [.., previous, current] => {
                let delta = current - previous;
                let pct = delta / previous.abs() * 100.0;
                (
                    delta.is_finite().then_some(delta),
                    pct.is_finite().then_some(pct),
                )
            }
            _ => (None, None),
        };
        Some(Metric {
            values,
            change,
            percent,
        })
    }
}
