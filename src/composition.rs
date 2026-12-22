//! Compose read-only views over one result selected by the host.
mod compact;
mod guide;
pub use compact::{LiveLayout, Registry, ValidationError, VaultRequest};
pub use guide::{ViewKind, prompt, prompt_for};

use crate::view::{Misfit, Show, View, project};
use serde::{Deserialize, Serialize};
use serde_json::Value;

/// Parse compact text with `str::parse` or deserialize JSON as `Node<Show>`.
/// Binding it replaces requests with views.
#[derive(Clone, Debug, PartialEq, Deserialize, Serialize)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
pub enum Node<T> {
    Card { title: String, children: Vec<Self> },
    Row(Vec<Self>),
    Stack(Vec<Self>),
    Grid(Vec<Self>),
    View(T),
}

impl<T> Node<T> {
    /// Count data views, excluding their layout containers.
    pub fn view_count(&self) -> usize {
        match self {
            Self::View(_) => 1,
            Self::Card { children, .. }
            | Self::Row(children)
            | Self::Stack(children)
            | Self::Grid(children) => children.iter().map(Self::view_count).sum(),
        }
    }
}

/// A layout with every visible field resolved from the host's data.
/// Deserialize only snapshots from the trusted host. Parse model output as
/// `Node<Show>` and bind it to the authorized source instead.
#[derive(Clone, Debug, PartialEq, Deserialize, Serialize)]
#[serde(transparent)]
pub struct Composition(pub(crate) Node<View>);

impl Composition {
    pub fn root(&self) -> &Node<View> {
        &self.0
    }
}

const MAX_NODES: usize = 32;
const MAX_DEPTH: usize = 6;

fn count_node(depth: usize, remaining: &mut usize) -> Result<(), &'static str> {
    if depth > MAX_DEPTH {
        return Err("Layouts allow at most six levels");
    }
    if *remaining == 0 {
        return Err("Layouts allow at most 32 nodes");
    }
    *remaining -= 1;
    Ok(())
}

impl Node<Show> {
    /// Resolve all children or reject the whole layout. Count containers and views.
    /// Use [`Registry::resolve`] for an error that names the field at fault.
    pub fn bind(self, source: &Value) -> Result<Composition, &'static str> {
        self.fit(source).map_err(|e| e.message)
    }

    fn fit(self, source: &Value) -> Result<Composition, Misfit> {
        let mut remaining = MAX_NODES;
        self.resolve(source, 1, &mut remaining).map(Composition)
    }

    fn resolve(
        self,
        source: &Value,
        depth: usize,
        remaining: &mut usize,
    ) -> Result<Node<View>, Misfit> {
        count_node(depth, remaining)?;
        let mut bind = |children: Vec<Self>| {
            if children.is_empty() {
                return Err("Layout groups need at least one child".into());
            }
            children
                .into_iter()
                .map(|child| child.resolve(source, depth + 1, remaining))
                .collect()
        };
        Ok(match self {
            Self::Card { title, children } => {
                if !crate::plain(&title, 80) {
                    return Err("Give the card a plain title of up to 80 characters".into());
                }
                Node::Card {
                    title,
                    children: bind(children)?,
                }
            }
            Self::Row(children) => Node::Row(bind(children)?),
            Self::Stack(children) => Node::Stack(bind(children)?),
            Self::Grid(children) => Node::Grid(bind(children)?),
            Self::View(show) => Node::View(project(&show, source)?),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn leaf() -> Node<Show> {
        serde_json::from_value(
            json!({"view":{"kind":"figures","title":"Orders","columns":["count"]}}),
        )
        .unwrap()
    }

    #[test]
    fn layout_limits_include_the_root_and_all_branches() {
        let data = json!({"count":7});
        let mut child = leaf();
        for _ in 0..5 {
            child = Node::Stack(vec![child]);
        }
        assert!(child.clone().bind(&data).is_ok());
        assert!(Node::Row(vec![child]).bind(&data).is_err());
        let group = Node::Grid(vec![leaf(); 14]);
        let mut children = vec![group.clone(), group, leaf()];
        assert!(Node::Stack(children.clone()).bind(&data).is_ok());
        children.push(leaf());
        assert!(Node::Stack(children).bind(&data).is_err());
    }

    #[test]
    fn invalid_groups_or_missing_data_reject_the_layout() {
        let data = json!({"count":7});
        assert!(Node::Grid(vec![]).bind(&data).is_err());
        assert!(
            Node::Card {
                title: " ".into(),
                children: vec![leaf()]
            }
            .bind(&data)
            .is_err()
        );
        let missing = serde_json::from_value(
            json!({"view":{"kind":"table","title":"Orders","columns":["unknown"]}}),
        )
        .unwrap();
        assert!(Node::Row(vec![leaf(), missing]).bind(&data).is_err());
        for invalid in [
            json!({"connection":"mail"}),
            json!({"form":{}}),
            json!({"row":[],"action":"send"}),
            json!({"card":{"title":"Hi","children":[],"url":"/"}}),
        ] {
            assert!(serde_json::from_value::<Node<Show>>(invalid).is_err());
        }
    }
}
