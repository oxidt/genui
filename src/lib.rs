//! Views built from JSON data and list cards supplied by the application.
/// Standalone card styles. Serve once as text/css.
pub const STYLESHEET: &str = include_str!("web/genui.css");
/// Optional, dependency-free ES module. Call `enhance(root)` after rendering.
pub const INTERACTIONS: &str = include_str!("web/genui.js");

pub mod blocks;
pub mod builder;
pub use builder::{inspect, suggest};
pub mod charts;
pub mod composition;
pub mod dashboard;
mod decision;
#[cfg(feature = "dioxus")]
pub mod dioxus;
pub mod form;
#[cfg(any(feature = "topcoat", feature = "dioxus"))]
mod icons;
#[cfg(any(feature = "topcoat", feature = "dioxus"))]
mod layout;
pub mod live;
pub mod metric;
pub use composition::{Registry, ValidationError, VaultRequest, ViewKind, prompt, prompt_for};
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
    Layout(composition::Composition),
    Block(blocks::Block),
    Decision(Decision),
}

impl Card {
    pub fn decode(role: &str, fields: &Map<String, Value>) -> Option<Self> {
        let payload = fields.get(role)?;
        match role {
            "decision" => Decision::decode(payload).map(Self::Decision),
            "layout" => composition::Composition::deserialize(payload)
                .ok()
                .map(Self::Layout),
            "view" => view::View::deserialize(payload).ok().map(Self::View),
            "block" => blocks::Block::deserialize(payload).ok().map(Self::Block),
            _ => None,
        }
    }
}

fn plain(text: &str, max: usize) -> bool {
    !text.is_empty()
        && text.chars().count() <= max
        && text.split_whitespace().collect::<Vec<_>>().join(" ") == text
        && !text.chars().any(|c| c.is_control() || matches!(c,
            '\u{200b}'..='\u{200f}' | '\u{202a}'..='\u{202e}' | '\u{2060}'..='\u{206f}' | '\u{feff}'))
}

fn valid_choices(choices: &[String]) -> bool {
    choices.iter().enumerate().all(|(i, choice)| {
        plain(choice, 60) && !choice.starts_with('/') && !choices[..i].contains(choice)
    })
}
