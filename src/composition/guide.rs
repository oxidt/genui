use super::{MAX_DEPTH, MAX_NODES};
use crate::view::MAX_COLUMNS;

/// Instructions for a model producing one compact layout. Supply as the
/// layout field description once the model has a result to reference.
pub fn prompt() -> String {
    format!(
        r#"Write one layout without Markdown. Name existing fields (a/b or "item name"). No data literals, inputs or actions.
Use JSON strings for titles and optional from pointers (default root). Put commas between the title and every field, spaces between children.
Max {MAX_NODES} nodes, {MAX_DEPTH} levels, 1-{MAX_COLUMNS} fields per view. Auto chooses a view for the named fields. Figures uses the first row. Bar and Line take label then number. Compare takes name then attributes for 2-4 rows. Optional pick uses zero-based indices. Metric takes an optional label then number, oldest row first, and shows the latest value and its change. Add at_least or at_most only for a target the user gave.
Examples (one per line):
Card("Sales") {{ Row {{ {} {} {} }} }}
Stack {{ Grid {{ {} {} }} {} }}"#,
        ViewKind::Figures.syntax(),
        ViewKind::Metric.syntax(),
        ViewKind::Line.syntax(),
        ViewKind::Bar.syntax(),
        ViewKind::Table.syntax(),
        ViewKind::Compare.syntax()
    )
}

/// The view names the host wants to teach for a particular request.
/// Restricting the guide is a prompt optimization, not access control.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum ViewKind {
    Figures,
    Table,
    Bar,
    Line,
    Compare,
    Metric,
}

impl ViewKind {
    fn syntax(self) -> &'static str {
        match self {
            Self::Figures => r#"Figures("Total", total)"#,
            Self::Table => r#"Table("Daily", day, count) from "/days""#,
            Self::Bar => r#"Bar("Orders", day, count) from "/days""#,
            Self::Line => r#"Line("Orders", day, count) from "/days""#,
            Self::Compare => r#"Compare("Plans", name, price) from "/plans" pick [0,2]"#,
            Self::Metric => r#"Metric("Orders today", day, count) from "/days" at_least 5"#,
        }
    }
}

/// Generate a stable prefix in canonical order, independent of host tool ordering.
/// An empty selection means the host should omit layout instructions.
pub fn prompt_for(kinds: &[ViewKind]) -> String {
    use ViewKind::*;
    const ALL: [ViewKind; 6] = [Figures, Table, Bar, Line, Compare, Metric];
    let selected: Vec<_> = ALL.into_iter().filter(|k| kinds.contains(k)).collect();
    if selected.is_empty() {
        return String::new();
    }
    if selected.len() == ALL.len() {
        return prompt();
    }
    let mut guide = String::from(
        "Write one layout without Markdown. Name existing fields only. No inputs or actions. Put commas between the title and every field. Optional from selects a JSON pointer (default root).",
    );
    if selected.len() > 1 {
        guide.push_str(&format!(r#" Separate children with spaces in Row, Stack, Grid or Card("Title"). Max {MAX_NODES} nodes, {MAX_DEPTH} levels."#));
    }
    if kinds.contains(&Bar) || kinds.contains(&Line) {
        guide.push_str(" Charts take label then number.");
    }
    if kinds.contains(&Compare) {
        guide.push_str(" Compare takes name then attributes for 2-4 rows. Optional pick [0,2] uses zero-based indices.");
    }
    if kinds.contains(&Metric) {
        guide.push_str(" Metric takes an optional label then number, oldest row first, and shows the latest value and its change. Add at_least or at_most only for a target the user gave.");
    }
    let example = selected
        .iter()
        .map(|kind| kind.syntax())
        .collect::<Vec<_>>()
        .join(" ");
    guide.push_str("\nExample:\n");
    if selected.len() > 1 {
        guide.push_str(&format!("Row {{ {example} }}"));
    } else {
        guide.push_str(&example);
    }
    guide
}

#[cfg(test)]
mod tests {
    use super::{ViewKind::*, *};
    use crate::{composition::Node, view::Show};
    #[test]
    fn stable_subset_mentions_only_available_views() {
        assert_eq!(prompt_for(&[]), "");
        assert_eq!(prompt_for(&[Bar, Table, Bar]), prompt_for(&[Table, Bar]));
        let guide = prompt_for(&[Bar, Table]);
        assert!(guide.contains("Bar(") && guide.contains("Table("));
        assert!(
            !guide.contains("Compare") && !guide.contains("Metric") && !guide.contains("Line(")
        );
        for kind in [Bar, Table, Figures, Line, Compare, Metric] {
            kind.syntax().parse::<Node<Show>>().unwrap();
        }
        assert_eq!(
            prompt_for(&[Metric, Bar, Table, Figures, Line, Compare]),
            prompt()
        );
    }
}
