//! Views built from JSON data and list cards supplied by the application.
pub mod blocks;
mod decision;
pub use decision::Decision;
#[cfg(feature = "topcoat")]
pub mod topcoat;
pub mod view;

use serde::Deserialize;
use serde_json::{Map, Value};

/// A card carried by a chat message. Unknown roles are left to the host.
#[derive(Debug, Clone, PartialEq)]
pub enum Card {
    View(view::View),
    Block(blocks::Block),
    Decision(Decision),
}

impl Card {
    pub fn decode(role: &str, fields: &Map<String, Value>) -> Option<Self> {
        let payload = fields.get(role)?;
        match role {
            "decision" => Decision::decode(payload).map(Self::Decision),
            "view" => view::View::deserialize(payload).ok().map(Self::View),
            "block" => blocks::Block::deserialize(payload).ok().map(Self::Block),
            _ => None,
        }
    }
}
