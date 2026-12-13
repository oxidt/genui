use super::{LiveLayout, Node, Parser, Show, Value, parse};
use std::collections::BTreeMap;

/// A per-host vocabulary of read-only components, expanded into ordinary views.
/// Build the registry for the current user. The host still authorizes the input data.
#[derive(Clone, Default)]
pub struct Registry {
    entries: BTreeMap<String, (String, Node<Show>)>,
}

impl Registry {
    /// Register a compact Card or view template. All its pointers are relative
    /// to the declared path. The model may replace only the outer title.
    pub fn register(&mut self, name: &str, path: &str, template: &str) -> Result<(), String> {
        if name.len() > 48
            || !name.starts_with(|c: char| c.is_ascii_uppercase())
            || !name.bytes().all(|c| c.is_ascii_alphanumeric())
            || matches!(
                name,
                "Card"
                    | "Row"
                    | "Stack"
                    | "Grid"
                    | "Table"
                    | "Figures"
                    | "Line"
                    | "Bar"
                    | "Compare"
                    | "Auto"
                    | "Form"
                    | "Multi"
                    | "Date"
                    | "Range"
                    | "Secret"
                    | "Text"
                    | "Button"
            )
            || self.entries.contains_key(name)
        {
            return Err("Supply a distinct component name starting with a capital letter".into());
        }
        if !path.starts_with('/') || !crate::plain(path, 256) {
            return Err("Supply a JSON pointer starting with /".into());
        }
        let mut node: Node<Show> = template.parse()?;
        if !matches!(node, Node::Card { .. } | Node::View(_)) {
            return Err("A component needs a titled Card or view".into());
        }
        scope(&mut node, path)?;
        self.entries
            .insert(name.to_owned(), (path.to_owned(), node));
        Ok(())
    }

    pub fn parse(&self, input: &str) -> Result<Node<Show>, String> {
        parse(input, |parser| parser.node(1, self)).map_err(|error| error.to_string())
    }

    /// Parse and bind atomically, retaining structured diagnostics for the host.
    pub fn resolve(
        &self,
        input: &str,
        source: &Value,
    ) -> Result<super::Composition, super::ValidationError> {
        parse(input, |parser| parser.node(1, self))?
            .bind(source)
            .map_err(|message| super::ValidationError::Binding { message })
    }

    pub fn stream(&self, source: Value) -> LiveLayout {
        LiveLayout {
            registry: self.clone(),
            ..LiveLayout::new(source)
        }
    }

    pub fn prompt(&self) -> String {
        let mut guide = crate::prompt();
        if !self.entries.is_empty() {
            guide.push_str("\nApp components (change only the title):");
            for (name, (path, _)) in &self.entries {
                guide.push_str(&format!(
                    "\n{name}(\"Title\") from {}",
                    Value::String(path.clone())
                ));
            }
        }
        guide
    }

    pub(super) fn expand(
        &self,
        name: &str,
        parser: &mut Parser<'_>,
    ) -> Result<Node<Show>, &'static str> {
        let (path, template) = self.entries.get(name).ok_or("Unknown layout component")?;
        let title = parser.title()?;
        if !crate::plain(&title, 80)
            || !parser.take(")")
            || !parser.take("from")
            || parser.json::<String>("Expected a component source")? != *path
        {
            return Err("Use a short title and the component's registered source");
        }
        let mut node = template.clone();
        match &mut node {
            Node::Card { title: target, .. } | Node::View(Show { title: target, .. }) => {
                *target = title
            }
            _ => unreachable!(),
        }
        Ok(node)
    }
}

fn scope(node: &mut Node<Show>, path: &str) -> Result<(), &'static str> {
    match node {
        Node::View(show) => {
            if !show.rows.is_empty() && !show.rows.starts_with('/') {
                return Err("Expected a relative JSON pointer within the component");
            }
            show.rows.insert_str(0, path);
        }
        Node::Card { children, .. }
        | Node::Row(children)
        | Node::Stack(children)
        | Node::Grid(children) => {
            for child in children {
                scope(child, path)?;
            }
        }
    }
    Ok(())
}
