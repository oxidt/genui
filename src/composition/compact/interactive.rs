//! Each entry point accepts one kind of card. Data layouts never grant actions.
use super::{Parser, ValidationError, parse};
use crate::{
    Decision,
    form::{Condition, Field, Form},
};
use std::str::FromStr;

impl Parser<'_> {
    fn expect(&mut self, token: &'static str) -> Result<(), &'static str> {
        if self.take(token) {
            Ok(())
        } else {
            Err(match token {
                "Card" => "Expected Card",
                "Form" => "Expected Form",
                "Button" => "Expected Button",
                "Text" => "Expected Text",
                "Secret" => "Expected Secret",
                "," => "Expected a comma",
                ")" => "Expected ')'",
                "{" => "Expected '{'",
                _ => "Expected '}'",
            })
        }
    }

    fn label(&mut self, component: &'static str) -> Result<String, &'static str> {
        self.expect(component)?;
        let text = self.title()?;
        self.expect(")")?;
        Ok(text)
    }

    fn button(&mut self, action: &str) -> Result<String, &'static str> {
        self.expect("Button")?;
        let label = self.title()?;
        self.expect(",")?;
        if self.word() != action || action.is_empty() {
            return Err("Button action is unavailable");
        }
        self.expect(")")?;
        Ok(label)
    }
}

impl FromStr for Decision {
    type Err = String;
    fn from_str(input: &str) -> Result<Self, String> {
        Self::parse_checked(input).map_err(|error| error.to_string())
    }
}

impl Decision {
    /// Parse with structured diagnostics, preserving the existing `FromStr` output.
    pub fn parse_checked(input: &str) -> Result<Self, ValidationError> {
        parse(input, |p| {
            let title = p.label("Card")?;
            p.expect("{")?;
            let mut replies = Vec::new();
            while !p.take("}") {
                if replies.len() == 4 {
                    return Err("At most four replies");
                }
                replies.push(p.button("reply")?);
            }
            Decision::new(title, replies)
        })
    }
}

impl FromStr for Form {
    type Err = String;
    fn from_str(input: &str) -> Result<Self, String> {
        Self::parse_checked(input).map_err(|error| error.to_string())
    }
}

impl Form {
    /// Parse with structured diagnostics, preserving the existing `FromStr` output.
    pub fn parse_checked(input: &str) -> Result<Self, ValidationError> {
        parse(input, |p| {
            let title = p.label("Form")?;
            p.expect("{")?;
            let mut fields = Vec::new();
            let mut conditions = Vec::new();
            while !p.take("}") {
                if fields.len() == 6 {
                    return Err("At most six fields");
                }
                let name = p.word();
                let label = p.title()?;
                fields.push(match name {
                    "Date" => Field::Date { label },
                    "Range" => {
                        p.expect(",")?;
                        let min = p
                            .word()
                            .parse()
                            .map_err(|_| "Expected an integer minimum")?;
                        p.expect(",")?;
                        Field::Range {
                            label,
                            min,
                            max: p
                                .word()
                                .parse()
                                .map_err(|_| "Expected an integer maximum")?,
                        }
                    }
                    "Multi" => {
                        p.expect(",")?;
                        Field::Multi {
                            label,
                            choices: p.json("Expected an array of choices")?,
                        }
                    }
                    _ => return Err("Expected Date, Range or Multi"),
                });
                p.expect(")")?;
                if p.take("when") {
                    let source = p.title()?;
                    p.expect(",")?;
                    let choice: String = p.json("Expected a quoted choice")?;
                    p.expect(")")?;
                    let (source, choice) = fields
                        .iter()
                        .enumerate()
                        .find_map(|(i, f)| {
                            if let Field::Multi { label, choices } = f
                                && label == &source
                            {
                                return choices.iter().position(|v| v == &choice).map(|c| (i, c));
                            }
                            None
                        })
                        .ok_or("Expected a choice from an earlier Multi")?;
                    conditions.push(Condition {
                        field: fields.len() - 1,
                        source,
                        choice,
                    });
                }
            }
            Form::new(title, fields)?.with_conditions(conditions)
        })
    }
}

/// Display metadata for a host-defined connection. There is deliberately no
/// credential value, URL or executable action in the result.
#[derive(Clone, Debug, PartialEq)]
pub struct VaultRequest {
    pub title: String,
    pub text: String,
    pub secret_label: String,
    pub button: String,
}

impl VaultRequest {
    /// Pass an app-owned template and the single action authorized for this
    /// connection. Open the host's vault UI only on a user gesture.
    pub fn parse(template: &str, authorized_action: &str) -> Result<Self, String> {
        parse(template, |p| {
            let title = p.label("Card")?;
            p.expect("{")?;
            let text = p.label("Text")?;
            let secret_label = p.label("Secret")?;
            let button = p.button(authorized_action)?;
            p.expect("}")?;
            if !crate::plain(&title, 80)
                || !crate::plain(&text, 160)
                || !crate::plain(&secret_label, 80)
                || !crate::plain(&button, 60)
            {
                return Err("Supply short, single-line labels");
            }
            Ok(Self {
                title,
                text,
                secret_label,
                button,
            })
        })
        .map_err(|error| error.to_string())
    }
}

impl Decision {
    pub fn prompt() -> &'static str {
        r#"For preferences only, 2-4 distinct replies. No secrets or approvals. Card("Travel?") { Button("Bus", reply) Button("Train", reply) }"#
    }
}

impl Form {
    pub fn prompt() -> &'static str {
        r#"One form with 1-6 distinct field labels. No credentials. Form("Trip") { Date("When") Multi("Travel", ["Bus","Train"]) Range("Days", 1, 5) }"#
    }

    /// Offer conditions only on surfaces that can show and hide fields.
    pub fn conditional_prompt() -> &'static str {
        r#"One form with 1-6 distinct field labels. No credentials. Optional when uses an earlier Multi choice. Form("Trip") { Date("When") Multi("Travel", ["Bus","Train"]) Range("Stops", 1, 5) when("Travel","Train") }"#
    }
}
