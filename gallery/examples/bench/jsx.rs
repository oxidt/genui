//! A JSX spelling of the same layouts, for comparison only. The library does not accept it.
use oxidt_genui::{composition::Node, view::Show};
use serde::de::DeserializeOwned;

/// The library guide of 0.9 with only the notation changed.
pub fn prompt() -> String {
    r#"Write one layout as JSX without Markdown. Name existing fields ("a/b" or "item name"). No data literals, inputs or actions.
Every view and Card takes a title. Optional from is a JSON pointer (default root).
Max 32 nodes, 6 levels, 1-6 fields per view. Auto chooses a view for the named fields. Figures uses the first row. Bar and Line take label then number. Compare takes name then attributes for 2-4 rows. Optional pick uses zero-based indices.
Examples (one per line):
<Card title="Sales"><Row><Figures title="Total" fields={["total"]} /><Line title="Orders" fields={["day","count"]} from="/days" /></Row></Card>
<Stack><Grid><Bar title="Orders" fields={["day","count"]} from="/days" /><Table title="Daily" fields={["day","count"]} from="/days" /></Grid><Compare title="Plans" fields={["name","price"]} from="/plans" pick={[0,2]} /></Stack>"#
        .into()
}

pub fn parse(input: &str) -> Result<Node<Show>, &'static str> {
    let mut reader = Reader(input.trim());
    let node = reader.node(1)?;
    if !reader.0.is_empty() {
        return Err("Expected a single layout");
    }
    Ok(node)
}

struct Reader<'a>(&'a str);

impl<'a> Reader<'a> {
    fn take(&mut self, token: &str) -> bool {
        let Some(rest) = self.0.strip_prefix(token) else {
            return false;
        };
        self.0 = rest.trim_start();
        true
    }

    fn word(&mut self) -> &'a str {
        let end = self
            .0
            .find(|c: char| !c.is_ascii_alphanumeric())
            .unwrap_or(self.0.len());
        let (word, rest) = self.0.split_at(end);
        self.0 = rest.trim_start();
        word
    }

    fn json<T: DeserializeOwned>(&mut self) -> Result<T, &'static str> {
        let mut values = serde_json::Deserializer::from_str(self.0).into_iter();
        let value = values
            .next()
            .and_then(Result::ok)
            .ok_or("Expected a valid attribute value")?;
        self.0 = self.0[values.byte_offset()..].trim_start();
        Ok(value)
    }

    fn braced<T: DeserializeOwned>(&mut self) -> Result<T, &'static str> {
        if !self.take("{") {
            return Err("Expected '{' before the list");
        }
        let value = self.json()?;
        if !self.take("}") {
            return Err("Expected '}' after the list");
        }
        Ok(value)
    }

    fn node(&mut self, depth: usize) -> Result<Node<Show>, &'static str> {
        if depth > 6 {
            return Err("Layouts allow at most six levels");
        }
        if !self.take("<") {
            return Err("Expected a tag");
        }
        let name = self.word();
        let (mut title, mut fields, mut from, mut pick) = (None, None, String::new(), vec![]);
        while !self.0.starts_with(['/', '>']) {
            let attribute = self.word();
            if !self.take("=") {
                return Err("Expected '=' after the attribute name");
            }
            match attribute {
                "title" => title = Some(self.json::<String>()?),
                "from" => from = self.json()?,
                "fields" => fields = Some(self.braced::<Vec<String>>()?),
                "pick" => pick = self.braced()?,
                _ => return Err("Unknown attribute"),
            }
        }
        if self.take("/") {
            if !self.take(">") {
                return Err("Expected '>' to end the tag");
            }
            if !matches!(
                name,
                "Auto" | "Table" | "Bar" | "Line" | "Figures" | "Compare"
            ) {
                return Err("Unknown view");
            }
            return Ok(Node::View(Show {
                kind: name.to_ascii_lowercase(),
                title: title.ok_or("Every view needs a title")?,
                rows: from,
                columns: fields.ok_or("Every view needs fields")?,
                pick,
                goal: None,
            }));
        }
        self.take(">");
        let mut children = vec![];
        while !self.take("</") {
            children.push(self.node(depth + 1)?);
        }
        if self.word() != name || !self.take(">") {
            return Err("Expected the matching closing tag");
        }
        if fields.is_some()
            || !from.is_empty()
            || !pick.is_empty()
            || (name != "Card" && title.is_some())
        {
            return Err("Layout groups take no data attributes, and only a Card takes a title");
        }
        match name {
            "Card" => Ok(Node::Card {
                title: title.ok_or("A Card needs a title")?,
                children,
            }),
            "Row" => Ok(Node::Row(children)),
            "Stack" => Ok(Node::Stack(children)),
            "Grid" => Ok(Node::Grid(children)),
            _ => Err("Unknown layout group"),
        }
    }
}

/// Spell a layout as JSX, so one expected answer checks both notations.
#[cfg(test)]
pub fn write(node: &Node<Show>) -> String {
    let group = |name: &str, children: &[Node<Show>]| {
        let inner: String = children.iter().map(write).collect();
        let tag = name.split(' ').next().unwrap();
        format!("<{name}>{inner}</{tag}>")
    };
    match node {
        Node::Card { title, children } => group(
            &format!("Card title={}", serde_json::json!(title)),
            children,
        ),
        Node::Row(children) => group("Row", children),
        Node::Stack(children) => group("Stack", children),
        Node::Grid(children) => group("Grid", children),
        Node::View(show) => {
            let (first, rest) = show.kind.split_at(1);
            let mut text = format!(
                "<{}{rest} title={} fields={{{}}}",
                first.to_uppercase(),
                serde_json::json!(show.title),
                serde_json::json!(show.columns)
            );
            if !show.rows.is_empty() {
                text += &format!(" from={}", serde_json::json!(show.rows));
            }
            if !show.pick.is_empty() {
                text += &format!(" pick={{{}}}", serde_json::json!(show.pick));
            }
            text + " />"
        }
    }
}
