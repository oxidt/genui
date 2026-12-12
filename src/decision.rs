//! A question with short replies. A choice is the entire message sent.
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Decision {
    pub(crate) title: String,
    pub(crate) choices: Vec<String>,
}

impl Decision {
    pub fn new(title: String, choices: Vec<String>) -> Result<Self, &'static str> {
        if !crate::plain(&title, 160) || !(2..=4).contains(&choices.len()) {
            return Err("Supply a short question and two to four replies");
        }
        if !crate::valid_choices(&choices) {
            return Err("Use distinct single-line replies up to 60 characters, without commands");
        }
        Ok(Self { title, choices })
    }

    pub fn title(&self) -> &str {
        &self.title
    }

    pub fn choices(&self) -> &[String] {
        &self.choices
    }

    pub fn decode(payload: &serde_json::Value) -> Option<Self> {
        Self::new(
            String::deserialize(payload.get("title")?).ok()?,
            Vec::deserialize(payload.get("choices")?).ok()?,
        )
        .ok()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn only_short_visible_distinct_replies_are_valid() {
        for choices in [
            json!(["one"]),
            json!(["1", "2", "3", "4", "5"]),
            json!(["A", "A"]),
            json!(["A", " "]),
            json!(["A", "/clear"]),
            json!(["A", " /new"]),
            json!(["A", "B\nC"]),
            json!(["A", "B\u{202e}C"]),
            json!(["A", "x".repeat(61)]),
            json!([{"label":"A","text":"B"},"C"]),
        ] {
            assert!(Decision::decode(&json!({"title":"Choose", "choices":choices})).is_none());
        }
    }
}
