//! Compact layout syntax. Strings and comparison indices use JSON escaping and types.
use super::{Composition, MAX_NODES, Node, count_node};
use crate::metric::Goal;
use crate::view::{MAX_COLUMNS, Misfit, Show};
use serde::de::DeserializeOwned;
use serde_json::Value;
use std::str::FromStr;

impl FromStr for Node<Show> {
    type Err = String;

    /// Parse one layout. Bind the result to host data to validate the requested views.
    ///
    /// ```
    /// use oxidt_genui::{composition::Node, view::Show};
    /// let layout: Node<Show> = r#"Line("Sales", day, total) from "/days""#.parse().unwrap();
    /// let result = serde_json::json!({"days":[{"day":"Mon","total":42}]});
    /// let report = layout.bind(&result).unwrap();
    /// ```
    fn from_str(input: &str) -> Result<Self, Self::Err> {
        Registry::default().parse(input)
    }
}

/// Messages are constant and source values are never copied. A binding error
/// names the requested field and the fields the data offers, so a model can
/// correct its layout. Log only `message` if field names are sensitive.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
#[serde(tag = "stage", rename_all = "snake_case")]
pub enum ValidationError {
    /// One-based coordinates in the compact input.
    Syntax {
        line: usize,
        column: usize,
        message: &'static str,
    },
    Binding {
        message: &'static str,
        /// The requested field or JSON pointer that does not fit.
        #[serde(skip_serializing_if = "Option::is_none")]
        name: Option<String>,
        /// Up to 24 names or pointers that do fit.
        #[serde(skip_serializing_if = "Vec::is_empty")]
        available: Vec<String>,
    },
}

impl From<Misfit> for ValidationError {
    fn from(error: Misfit) -> Self {
        Self::Binding {
            message: error.message,
            name: error.name,
            available: error.available,
        }
    }
}

/// A name as the layout syntax writes it.
fn written(name: &str) -> String {
    if name.is_empty() || name.starts_with('/') || !name.chars().all(word_char) {
        Value::from(name).to_string()
    } else {
        name.to_owned()
    }
}

impl std::fmt::Display for ValidationError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Syntax {
                line,
                column,
                message,
            } => write!(f, "Line {line}, column {column}: {message}"),
            Self::Binding {
                message,
                name,
                available,
            } => {
                f.write_str(message)?;
                if let Some(name) = name {
                    write!(f, ": {}", written(name))?;
                }
                if !available.is_empty() {
                    let names: Vec<_> = available.iter().map(|n| written(n)).collect();
                    write!(f, ". Available: {}", names.join(", "))?;
                }
                Ok(())
            }
        }
    }
}

impl std::error::Error for ValidationError {}

fn parse<T>(
    input: &str,
    read: impl FnOnce(&mut Parser<'_>) -> Result<T, &'static str>,
) -> Result<T, ValidationError> {
    let mut parser = Parser {
        rest: input.trim_start(),
        remaining: MAX_NODES,
        preview: false,
    };
    let error = match read(&mut parser) {
        Ok(value) if parser.rest.is_empty() => return Ok(value),
        Ok(_) => "Expected a single layout",
        Err(message) => message,
    };
    let prefix = &input[..input.len() - parser.rest.len()];
    let line = prefix.matches('\n').count() + 1;
    let column = prefix.rsplit('\n').next().unwrap().chars().count() + 1;
    Err(ValidationError::Syntax {
        line,
        column,
        message: error,
    })
}

mod interactive;
mod registry;
pub use interactive::VaultRequest;
pub use registry::Registry;

fn word_char(c: char) -> bool {
    c.is_ascii_alphanumeric() || "_-/~".contains(c)
}

struct Parser<'a> {
    rest: &'a str,
    remaining: usize,
    preview: bool,
}

impl<'a> Parser<'a> {
    fn take(&mut self, token: &str) -> bool {
        if let Some(rest) = self.rest.strip_prefix(token) {
            self.rest = rest.trim_start();
            return true;
        }
        false
    }

    fn word(&mut self) -> &'a str {
        let end = self.rest.find(|c| !word_char(c)).unwrap_or(self.rest.len());
        let (word, rest) = self.rest.split_at(end);
        self.rest = rest.trim_start();
        word
    }

    fn json<T: DeserializeOwned>(&mut self, message: &'static str) -> Result<T, &'static str> {
        let mut stream = serde_json::Deserializer::from_str(self.rest).into_iter::<T>();
        let value = stream.next().ok_or(message)?.map_err(|_| message)?;
        self.rest = self.rest[stream.byte_offset()..].trim_start();
        Ok(value)
    }

    fn title(&mut self) -> Result<String, &'static str> {
        if !self.take("(") {
            return Err("Expected '(' before the title");
        }
        self.json("Expected a double-quoted title")
    }

    fn node(&mut self, depth: usize, registry: &Registry) -> Result<Node<Show>, &'static str> {
        count_node(depth, &mut self.remaining)?;
        match self.word() {
            "Card" => {
                let title = self.title()?;
                if !self.take(")") {
                    return Err("Expected ')' after the card title");
                }
                Ok(Node::Card {
                    title,
                    children: self.children(depth, registry)?,
                })
            }
            "Row" => Ok(Node::Row(self.children(depth, registry)?)),
            "Stack" => Ok(Node::Stack(self.children(depth, registry)?)),
            "Grid" => Ok(Node::Grid(self.children(depth, registry)?)),
            name @ ("Auto" | "Table" | "Bar" | "Line" | "Figures" | "Compare" | "Metric") => {
                self.view(name)
            }
            name => registry.expand(name, self),
        }
    }

    fn children(
        &mut self,
        depth: usize,
        registry: &Registry,
    ) -> Result<Vec<Node<Show>>, &'static str> {
        if !self.take("{") {
            return Err("Expected '{' before the children");
        }
        let mut children = Vec::new();
        while !self.take("}") {
            if self.rest.is_empty() {
                if self.preview {
                    break;
                }
                return Err("Expected '}' to close the group");
            }
            match self.node(depth + 1, registry) {
                Ok(child) => children.push(child),
                // A fragment may end inside the next child. Keep only the
                // complete prefix, never skip ahead to a later sibling.
                Err(_) if self.preview => {
                    self.rest = "";
                    break;
                }
                Err(error) => return Err(error),
            }
        }
        if children.is_empty() {
            return Err("Layout groups need at least one child");
        }
        Ok(children)
    }

    fn view(&mut self, name: &str) -> Result<Node<Show>, &'static str> {
        let title = self.title()?;
        let mut columns = Vec::new();
        while self.take(",") {
            if columns.len() == MAX_COLUMNS {
                return Err("Name one to six columns");
            }
            let field: String = if self.rest.starts_with('"') {
                self.json("Expected a quoted field name")?
            } else {
                self.word().into()
            };
            if field.is_empty() {
                return Err("Expected a field name");
            }
            columns.push(field);
        }
        if columns.is_empty() {
            return Err("Expected a comma and field name, then ')'");
        }
        if !self.take(")") {
            return Err("Expected ',' between fields or ')' after the last field");
        }
        let has_from = self.take("from");
        let rows = if has_from {
            self.json("Expected a quoted JSON pointer after 'from'")?
        } else {
            String::new()
        };
        let pick = if name == "Compare" && self.take("pick") {
            let indices: Vec<usize> = self.json("Expected row indices such as [0, 2]")?;
            if !(2..=4).contains(&indices.len()) {
                return Err("Pick two to four rows");
            }
            indices
        } else {
            Vec::new()
        };
        const TARGET: &str = "Expected a number after the target";
        let goal = if name != "Metric" {
            None
        } else if self.take("at_least") {
            Some(Goal::AtLeast(self.json(TARGET)?))
        } else if self.take("at_most") {
            Some(Goal::AtMost(self.json(TARGET)?))
        } else {
            None
        };
        // A later fragment can still change what this view reads or its target.
        let can_extend = match name {
            "Compare" => pick.is_empty(),
            "Metric" => true,
            _ => !has_from,
        };
        if self.preview
            && can_extend
            && !self.rest.starts_with('}')
            && !self.rest.starts_with(|c: char| c.is_ascii_uppercase())
        {
            return Err("Waiting for the end of the view");
        }
        Ok(Node::View(Show {
            kind: name.to_ascii_lowercase(),
            title,
            rows,
            columns,
            pick,
            goal,
        }))
    }
}

fn explain(error: Misfit) -> String {
    ValidationError::from(error).to_string()
}

/// A single compact layout arriving in UTF-8 fragments. Only `finish`
/// confirms the entire document. Drop the stream to cancel generation.
pub struct LiveLayout {
    registry: Registry,
    source: Value,
    text: String,
    shown: usize,
}

impl LiveLayout {
    pub fn new(source: Value) -> Self {
        Self {
            registry: Registry::default(),
            source,
            text: String::new(),
            shown: 0,
        }
    }

    /// Append a model delta. Return the latest bound snapshot only when
    /// another view is ready. Stop on error and keep the last good snapshot.
    pub fn push(&mut self, delta: &str) -> Result<Option<Composition>, String> {
        if self.text.len() + delta.len() > 64 * 1024 {
            return Err("A streamed layout allows up to 64 KiB of text".into());
        }
        self.text.push_str(delta);
        // Only a sibling, closing group, row path or pick list can commit a view.
        if !delta.contains(|c: char| c.is_ascii_uppercase() || matches!(c, '}' | '"' | ']')) {
            return Ok(None);
        }
        let mut parser = Parser {
            rest: self.text.trim_start(),
            remaining: MAX_NODES,
            preview: true,
        };
        let Ok(layout) = parser.node(1, &self.registry) else {
            return Ok(None);
        };
        let count = layout.view_count();
        if count <= self.shown {
            return Ok(None);
        }
        let snapshot = layout.fit(&self.source).map_err(explain)?;
        self.shown = count;
        Ok(Some(snapshot))
    }

    /// Recheck the complete input with the strict parser, including trailing text.
    pub fn finish(self) -> Result<Composition, String> {
        let layout = self.registry.parse(&self.text)?;
        layout.fit(&self.source).map_err(explain)
    }
}
