//! Host-defined, structured questions. Keep the form on the server and
//! validate submitted pairs against that same definition.
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Deserialize, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum Field {
    Date { label: String },
    Multi { label: String, choices: Vec<String> },
    Range { label: String, min: i32, max: i32 },
}

impl Field {
    pub fn label(&self) -> &str {
        match self {
            Self::Date { label } | Self::Multi { label, .. } | Self::Range { label, .. } => label,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(try_from = "Definition")]
pub struct Form {
    title: String,
    fields: Vec<Field>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    conditions: Vec<Condition>,
}

/// Indices in the original definition. Only an earlier Multi can control a field.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Condition {
    pub field: usize,
    pub source: usize,
    pub choice: usize,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Definition {
    title: String,
    fields: Vec<Field>,
    #[serde(default)]
    conditions: Vec<Condition>,
}

impl TryFrom<Definition> for Form {
    type Error = &'static str;

    fn try_from(raw: Definition) -> Result<Self, Self::Error> {
        Self::new(raw.title, raw.fields)?.with_conditions(raw.conditions)
    }
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Submission {
    pub title: String,
    pub answers: Vec<Answer>,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Answer {
    pub label: String,
    pub value: AnswerValue,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(untagged)]
pub enum AnswerValue {
    Date(String),
    Multi(Vec<String>),
    Range(i32),
}

impl Form {
    pub fn new(title: String, fields: Vec<Field>) -> Result<Self, &'static str> {
        if !crate::plain(&title, 160) || !(1..=6).contains(&fields.len()) {
            return Err("Supply a short title and one to six fields");
        }
        for (i, field) in fields.iter().enumerate() {
            if !crate::plain(field.label(), 80)
                || fields[..i].iter().any(|f| f.label() == field.label())
            {
                return Err("Use distinct single-line field labels up to 80 characters");
            }
            match field {
                Field::Multi { choices, .. }
                    if !(2..=12).contains(&choices.len()) || !crate::valid_choices(choices) =>
                {
                    return Err("Supply two to twelve distinct, short choices without commands");
                }
                Field::Range { min, max, .. } if min >= max => {
                    return Err("The minimum must be below the maximum");
                }
                _ => {}
            }
        }
        Ok(Self {
            title,
            fields,
            conditions: Vec::new(),
        })
    }

    pub(crate) fn with_conditions(
        mut self,
        conditions: Vec<Condition>,
    ) -> Result<Self, &'static str> {
        for rule in conditions {
            if rule.field >= self.fields.len()
                || rule.source >= rule.field
                || self.condition(rule.field).is_some()
                || !matches!(&self.fields[rule.source], Field::Multi { choices, .. } if rule.choice < choices.len())
            {
                return Err("Use one condition per field with a choice from an earlier Multi");
            }
            self.conditions.push(rule);
        }
        Ok(self)
    }

    pub(crate) fn condition(&self, field: usize) -> Option<&Condition> {
        self.conditions.iter().find(|c| c.field == field)
    }

    #[cfg(any(feature = "topcoat", feature = "dioxus"))]
    pub(crate) fn trigger(&self, field: usize) -> Option<String> {
        self.condition(field)
            .map(|rule| format!("{}:{}", rule.source, rule.choice))
    }

    /// Conditional forms require the browser module to reveal dependent fields.
    pub fn is_conditional(&self) -> bool {
        !self.conditions.is_empty()
    }

    pub fn title(&self) -> &str {
        &self.title
    }

    pub fn fields(&self) -> &[Field] {
        &self.fields
    }

    /// Pass only this card's fields, retaining repeated checkbox names.
    pub fn submit(&self, pairs: &[(String, String)]) -> Result<Submission, String> {
        let mut answers = Vec::new();
        let mut used = 0;
        // Only previously validated, visible selections may reveal another field.
        let mut selected = Vec::new();
        for (i, field) in self.fields.iter().enumerate() {
            if self
                .condition(i)
                .is_some_and(|rule| !selected.contains(&(rule.source, rule.choice)))
            {
                continue;
            }
            let name = format!("field_{i}");
            let values: Vec<_> = pairs
                .iter()
                .filter(|(k, _)| k == &name)
                .map(|(_, v)| v.as_str())
                .collect();
            used += values.len();
            let label = field.label().to_owned();
            let value = match (field, values.as_slice()) {
                (Field::Date { .. }, [date]) if valid_date(date) => {
                    AnswerValue::Date(date.to_string())
                }
                (Field::Date { .. }, _) => return Err(format!("{label} needs one valid date")),
                (Field::Multi { choices, .. }, _) => {
                    let picked: Vec<_> = choices
                        .iter()
                        .filter(|c| values.contains(&c.as_str()))
                        .cloned()
                        .collect();
                    if picked.is_empty() {
                        return Err(format!("Choose at least one option for “{label}”."));
                    }
                    if picked.len() != values.len() {
                        return Err(format!("Unexpected or repeated option for “{label}”."));
                    }
                    for (at, choice) in choices.iter().enumerate() {
                        if picked.contains(choice) {
                            selected.push((i, at));
                        }
                    }
                    AnswerValue::Multi(picked)
                }
                (Field::Range { min, max, .. }, values) => {
                    let n = match values {
                        [raw] => raw.parse::<i32>().ok(),
                        _ => None,
                    };
                    AnswerValue::Range(n.filter(|n| (min..=max).contains(&n)).ok_or_else(|| {
                        format!("{label} needs one whole number from {min} to {max}")
                    })?)
                }
            };
            answers.push(Answer { label, value });
        }
        if used != pairs.len() {
            return Err("Unexpected field".into());
        }
        Ok(Submission {
            title: self.title.clone(),
            answers,
        })
    }
}

// HTML date values, restricted to four-digit Gregorian years.
fn valid_date(value: &str) -> bool {
    if value.len() != 10
        || !value.bytes().enumerate().all(|(i, b)| match i {
            4 | 7 => b == b'-',
            _ => b.is_ascii_digit(),
        })
    {
        return false;
    }
    let year: u16 = value[..4].parse().unwrap();
    let leap = year.is_multiple_of(4) && (!year.is_multiple_of(100) || year.is_multiple_of(400));
    let days = match &value[5..7] {
        "02" => {
            if leap {
                29
            } else {
                28
            }
        }
        "04" | "06" | "09" | "11" => 30,
        "01" | "03" | "05" | "07" | "08" | "10" | "12" => 31,
        _ => return false,
    };
    year > 0 && (1..=days).contains(&value[8..].parse::<u8>().unwrap())
}
