//! Local edits to a reviewable draft. No transcript or sample values are saved.
use super::{Goal, Show, Value, draft, words};
use crate::view::number;

pub(super) fn goal(clause: &str) -> Result<Option<Goal>, &'static str> {
    for (phrase, lower_bound) in [
        ("at least ", true),
        ("at most ", false),
        ("target of ", true),
    ] {
        if let Some((_, rest)) = clause.split_once(phrase) {
            let n = rest
                .split_whitespace()
                .next()
                .and_then(|s| number(s.trim_end_matches([',', '.'])))
                .ok_or("Give the target a number, like at least 100.")?;
            return Ok(Some(if lower_bound {
                Goal::AtLeast(n)
            } else {
                Goal::AtMost(n)
            }));
        }
    }
    Ok(None)
}

/// Input indexes refer to the same ordered sources used for [draft].
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Draft {
    pub cards: Vec<(usize, Show)>,
    /// Last edited card, used for pronouns like “it”.
    pub focus: Option<usize>,
}

impl Draft {
    fn target(&self, text: &str) -> Result<usize, &'static str> {
        let s = words(text);
        let tokens = s.split_whitespace().collect::<Vec<_>>();
        let ordinals = ["first", "second", "third", "fourth", "fifth", "sixth"];
        for (i, word) in tokens.iter().enumerate() {
            let pos = if *word == "last" {
                self.cards.len().checked_sub(1)
            } else if *word == "card"
                && let Some(n) = tokens.get(i + 1).and_then(|n| n.parse::<usize>().ok())
            {
                Some(n.checked_sub(1).ok_or("Card numbers start at 1.")?)
            } else {
                ordinals.iter().position(|v| v == word)
            };
            if let Some(index) = pos {
                return (index < self.cards.len())
                    .then_some(index)
                    .ok_or("That card number is out of range.");
            }
        }
        if tokens.iter().any(|w| matches!(*w, "it" | "this" | "that")) {
            return self
                .focus
                .filter(|&i| i < self.cards.len())
                .ok_or("Choose a card by number first.");
        }
        let mut matches = self.cards.iter().enumerate().filter(|(_, (_, show))| {
            s.contains(&words(&show.title))
                || show.columns.iter().any(|c| s.contains(&words(c)))
                || s.contains(&words(&show.kind))
        });
        if let Some((index, _)) = matches.next()
            && matches.next().is_none()
        {
            return Ok(index);
        }
        Err("Identify one card, for example “make card 2 a table”.")
    }

    /// Return a new draft only if every edit can be resolved and rendered.
    pub fn refine(&self, prompt: &str, inputs: &[(&str, &Value)]) -> Result<Self, &'static str> {
        let mut next = self.clone();
        let normalized = prompt.replace(" and then ", ";");
        for clause in normalized
            .split([';', '\n'])
            .map(str::trim)
            .filter(|s| !s.is_empty())
        {
            next.edit(clause, inputs)?;
        }
        if &next == self {
            return Err("No changes to preview.");
        }
        Ok(next)
    }

    fn edit(&mut self, clause: &str, inputs: &[(&str, &Value)]) -> Result<(), &'static str> {
        let lower = clause.to_ascii_lowercase();
        let text = lower.trim_end_matches(['.', '!', '?']);
        if let Some(request) = text
            .strip_prefix("add ")
            .or_else(|| text.strip_prefix("also show "))
        {
            let (cards, missed) = draft(request, inputs);
            if cards.is_empty() || !missed.is_empty() {
                return Err("Name a field from an open source to add.");
            }
            self.cards.extend(cards);
            self.focus = self.cards.len().checked_sub(1);
            return Ok(());
        }
        let (verb, rest) = text
            .split_once(' ')
            .ok_or("Try “add visitors trend” or “remove card 2”.")?;
        if verb == "replace" {
            let (subject, request) = rest
                .split_once(" with ")
                .ok_or("Try “replace card 2 with a visitors trend”.")?;
            let index = self.target(subject)?;
            let (mut cards, missing) = draft(request, inputs);
            if cards.len() != 1 || !missing.is_empty() {
                return Err("Name one source and the fields to use for this card.");
            }
            self.cards[index] = cards.remove(0);
            self.focus = Some(index);
            return Ok(());
        }
        let (subject, suffix) = rest.rsplit_once(" to ").unwrap_or((rest, ""));
        let subject = if verb == "make" {
            subject.split_once(" a ").map_or(subject, |(name, _)| name)
        } else {
            subject
        };
        let index = self.target(subject)?;
        match verb {
            "remove" | "delete" if rest.contains("target") || rest.contains("goal") => {
                self.cards[index].1.goal = None;
                self.focus = Some(index);
                return Ok(());
            }
            "remove" | "delete" if rest.contains(" from ") || rest.contains(" and ") => {
                return Err("Remove one card at a time, or use the field picker.");
            }
            "remove" | "delete" => {
                self.cards.remove(index);
                self.focus = None;
                return Ok(());
            }
            "move" => {
                let position = match suffix.trim_start_matches("the ") {
                    "top" | "first" | "front" => 0,
                    "bottom" | "last" | "end" => self.cards.len() - 1,
                    _ => return Err("Move a card to the top or bottom."),
                };
                let card = self.cards.remove(index);
                self.cards.insert(position, card);
                self.focus = Some(position);
                return Ok(());
            }
            _ => {}
        }
        let (source, layout) = &mut self.cards[index];
        let (_, data) = inputs
            .get(*source)
            .ok_or("Reopen the source for this card.")?;
        match verb {
            "rename" => {
                let title = clause[text.len() - suffix.len()..text.len()]
                    .trim()
                    .trim_matches('"');
                if title.is_empty() || title.chars().count() > 80 {
                    return Err("Rename a card to a title of 1–80 characters.");
                }
                layout.title = title.into();
            }
            "make" | "change" | "turn" | "set" | "show" | "switch" => {
                let request = words(if !suffix.is_empty() {
                    suffix
                } else if let Some((_, kind)) = rest.split_once(" a ") {
                    kind
                } else {
                    rest
                });
                let target = goal(text)?;
                let kind = if target.is_some() || request.contains(" sparkline ") {
                    "metric"
                } else {
                    [
                        "table", "bar", "line", "metric", "figures", "compare", "auto",
                    ]
                    .into_iter()
                    .find(|kind| request.contains(&words(kind)))
                    .ok_or(
                        "Try a line, bar, table, metric or target like “set it to at least 100”.",
                    )?
                };
                if kind == "metric"
                    && data.pointer(&layout.rows).is_some_and(Value::is_object)
                    && layout.columns.len() > 1
                {
                    let chosen = layout
                        .columns
                        .iter()
                        .filter(|c| request.contains(&words(c)))
                        .cloned()
                        .collect::<Vec<_>>();
                    if chosen.len() != 1 {
                        return Err("Choose one numeric field for this metric.");
                    }
                    layout.columns = chosen;
                }
                layout.kind = kind.into();
                layout.goal = if kind == "metric" {
                    target.or(layout.goal)
                } else {
                    None
                };
            }
            _ => return Err("Try add, rename, make, set, move or remove."),
        }
        layout.render(data)?;
        self.focus = Some(index);
        Ok(())
    }
}
