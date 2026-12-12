//! List cards built by the application from its stored results.
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Block {
    List(List),
}

/// Rows, in groups: a day each, or one group without a heading.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct List {
    pub title: String,
    /// Short lines under the title: the source and how fresh it is first.
    #[serde(default)]
    pub notes: Vec<String>,
    pub groups: Vec<Group>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Group {
    /// A day, `2026-11-16`, written out by the renderer in the reader's way.
    pub day: Option<String>,
    pub items: Vec<Item>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Item {
    /// `08:12`, the reader's local time.
    pub time: Option<String>,
    /// `08:45`: when it ends.
    pub until: Option<String>,
    pub title: String,
    pub detail: Option<String>,
    /// A short mark next to the time, such as a delay: `+4`.
    pub badge: Option<Badge>,
    pub status: Option<Status>,
    /// Drawn in bold: something not yet seen, such as an unread mail.
    #[serde(default)]
    pub strong: bool,
    pub action: Option<Action>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Badge {
    pub text: String,
    pub tone: Tone,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Tone {
    Neutral,
    Bad,
}

/// What changed about an item; the renderer marks it, the same way for every
/// source.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Status {
    /// Struck through, no action.
    Cancelled,
    /// Not as planned: another platform, teacher, room or time.
    Changed,
}

/// What a tap does.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Action {
    /// Open the source's own page.
    Open { label: String, url: String },
    /// Send `text` as the user's next message. Fixed words of ours only:
    /// nothing a mail or page says may end up in it.
    Send { label: String, text: String },
}

impl Action {
    /// A link the server built to `host`, and only an https one to exactly
    /// that host; anything else is no link at all.
    pub fn open(label: String, url: String, host: &str) -> Option<Self> {
        let rest = url.strip_prefix("https://")?;
        let end = rest.find(['/', '?', '#']).unwrap_or(rest.len());
        (rest[..end] == *host).then_some(Self::Open { label, url })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_an_https_link_to_the_sources_own_host_is_kept() {
        let open = |url: &str| Action::open("Book".into(), url.into(), "www.bahn.de");
        assert!(open("https://www.bahn.de/buchung#x").is_some());
        for refused in [
            "http://www.bahn.de/",
            "https://www.bahn.de.evil.example/",
            "https://evil.example/www.bahn.de",
            "javascript:alert(1)",
        ] {
            assert!(open(refused).is_none(), "{refused}");
        }
    }

    #[test]
    fn a_block_serializes_with_its_kind() {
        let block = Block::List(List {
            title: "T".into(),
            notes: vec![],
            groups: vec![Group {
                day: None,
                items: vec![Item {
                    title: "RE7".into(),
                    status: Some(Status::Changed),
                    ..Item::default()
                }],
            }],
        });
        let json = serde_json::to_value(&block).unwrap();
        assert_eq!(json["kind"], "list");
        assert_eq!(json["groups"][0]["items"][0]["status"], "changed");
    }
}
