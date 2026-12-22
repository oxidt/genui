//! Incremental results. The host owns the job, ordering and transport.
use crate::composition::{Composition, Node};
use crate::view::{MAX_ROWS, Show, View, empty_view, project_row};
use serde::Serialize;
use serde_json::Value;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub struct Progress {
    done: usize,
    total: usize,
}

impl Progress {
    pub fn new(done: usize, total: usize) -> Result<Self, &'static str> {
        if total == 0 || done > total {
            return Err("Supply a positive total and a completed count within it");
        }
        Ok(Self { done, total })
    }

    pub fn done(self) -> usize {
        self.done
    }
    pub fn total(self) -> usize {
        self.total
    }
    pub fn percent(self) -> u8 {
        (self.done as u128 * 100 / self.total as u128) as u8
    }
    pub fn complete(self) -> bool {
        self.done == self.total
    }
}

/// One table or chart per run. Push source objects in order, never HTML or preformatted cells.
pub struct LiveView {
    show: Show,
    view: View,
    total: usize,
}

impl LiveView {
    pub fn new(show: Show, total: usize) -> Result<Self, &'static str> {
        if !(1..=MAX_ROWS).contains(&total) {
            return Err("A live view takes one to fifty rows");
        }
        if !matches!(show.kind.as_str(), "line" | "bar" | "table")
            || !show.rows.is_empty()
            || !show.pick.is_empty()
        {
            return Err("Stream individual rows into a table, bar chart or line chart");
        }
        let view = empty_view(&show)?;
        Ok(Self { show, view, total })
    }

    /// A rejected row leaves the last good snapshot and its progress intact.
    pub fn push(&mut self, row: &Value) -> Result<(), &'static str> {
        if self.progress().complete() {
            return Err("This view is complete");
        }
        if !row.is_object() {
            return Err("A streamed row must be an object");
        }
        self.view
            .rows
            .push(project_row(&self.show, row).map_err(|(_, message)| message)?);
        Ok(())
    }

    pub fn view(&self) -> &View {
        &self.view
    }

    pub fn progress(&self) -> Progress {
        Progress {
            done: self.view.rows.len(),
            total: self.total,
        }
    }
}

/// A layout bound to successive snapshots of one authorized data source.
/// Keep one instance per source and discard it when access ends.
pub struct ReactiveLayout {
    layout: Node<Show>,
    current: Composition,
    revision: u64,
}

impl ReactiveLayout {
    pub fn new(layout: Node<Show>, revision: u64, data: &Value) -> Result<Self, &'static str> {
        let current = layout.clone().bind(data)?;
        Ok(Self {
            layout,
            current,
            revision,
        })
    }

    pub fn current(&self) -> &Composition {
        &self.current
    }

    /// Return true only if a newer valid snapshot changes what is displayed.
    /// A failed bind leaves both the previous revision and card untouched.
    pub fn refresh(&mut self, revision: u64, data: &Value) -> Result<bool, &'static str> {
        if revision <= self.revision {
            return Ok(false);
        }
        let next = self.layout.clone().bind(data)?;
        self.revision = revision;
        if next == self.current {
            return Ok(false);
        }
        self.current = next;
        Ok(true)
    }
}
