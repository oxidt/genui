//! Inspect authorized JSON once, then save an editable field selection.
//! Only the host knows how to fetch data or which fields a viewer can access.
use crate::metric::Goal;
use crate::view::{MAX_COLUMNS, MAX_ROWS, Show, heading};
use serde_json::Value;
mod conversation;
pub use conversation::Draft;

pub const KINDS: [&str; 7] = [
    "auto", "metric", "figures", "line", "bar", "table", "compare",
];

/// One selectable object or list of objects. Paths are escaped JSON pointers.
/// No sample values are retained.
#[derive(Clone, Debug, PartialEq)]
pub struct Group {
    pub rows: String,
    pub columns: Vec<String>,
    numbers: Vec<String>,
    list: bool,
}

fn time_key(path: &str) -> bool {
    matches!(
        path.rsplit('/')
            .next()
            .unwrap_or_default()
            .to_ascii_lowercase()
            .as_str(),
        "time" | "timestamp" | "date" | "day" | "hour" | "week" | "month" | "year" | "bucket"
    )
}

fn escape(s: &str) -> String {
    s.replace('~', "~0").replace('/', "~1")
}

/// Find up to 64 row groups and 100 scalar fields per group. Nested objects in
/// lists stay relative to each row. Omit fields missing from any displayed row.
pub fn inspect(data: &Value) -> Vec<Group> {
    fn walk(value: &Value, path: String, out: &mut Vec<Group>) {
        if out.len() >= 64 || path.len() > 512 {
            return;
        }
        // A view shows either the first or the last rows, so check both ends.
        let rows: Vec<&Value> = match value {
            Value::Array(a) => {
                let head = a.len().min(MAX_ROWS);
                let tail = a.len().saturating_sub(MAX_ROWS).max(head);
                a[..head].iter().chain(&a[tail..]).collect()
            }
            Value::Object(_) => vec![value],
            _ => return,
        };
        let Some(object) = rows.first().and_then(|row| row.as_object()) else {
            return;
        };
        let mut group = Group {
            rows: path.clone(),
            columns: vec![],
            numbers: vec![],
            list: value.is_array(),
        };
        let mut pending = vec![(String::new(), object)];
        while let Some((prefix, entries)) = pending.pop() {
            for (key, v) in entries {
                if key.is_empty() || key.len() > 256 || v.is_array() {
                    continue;
                }
                let name = format!("{prefix}{}", escape(key));
                if name.len() > 512 {
                    continue;
                }
                if let Some(nested) = v.as_object() {
                    if group.list {
                        pending.push((format!("{name}/"), nested));
                    }
                    continue;
                }
                let pointer = format!("/{name}");
                if !rows.iter().all(|row| {
                    row.pointer(&pointer)
                        .is_some_and(|v| !v.is_object() && !v.is_array())
                }) {
                    continue;
                }
                if rows
                    .iter()
                    .all(|row| row.pointer(&pointer).is_some_and(Value::is_number))
                {
                    group.numbers.push(name.clone());
                }
                group.columns.push(name);
                if group.columns.len() == 100 {
                    pending.clear();
                    break;
                }
            }
        }
        if !group.columns.is_empty() {
            out.push(group)
        }
        if value.is_object() {
            for (key, child) in object {
                if child.is_object() || child.is_array() {
                    walk(child, format!("{path}/{}", escape(key)), out);
                }
                if out.len() >= 64 {
                    break;
                }
            }
        }
    }
    let mut groups = Vec::new();
    walk(data, String::new(), &mut groups);
    groups
}

/// Names listed when a selection fails. Enough to correct it, short enough to resend.
const MAX_NAMES: usize = 24;

/// Pointers a view can read rows from.
pub(crate) fn row_groups(data: &Value) -> Vec<String> {
    let groups = inspect(data).into_iter().map(|g| g.rows);
    groups.take(MAX_NAMES).collect()
}

/// Fields a view can name at `rows`, including `a/b` inside nested objects.
/// Without any, the pointers that do lead to fields.
pub(crate) fn fields(data: &Value, rows: &str, numeric: bool) -> Vec<String> {
    let mut names = Vec::new();
    for group in inspect(data) {
        let Some(nested) = group.rows.strip_prefix(rows) else {
            continue;
        };
        let prefix = match nested.strip_prefix('/') {
            None if nested.is_empty() => String::new(),
            Some(path) if !group.list => format!("{path}/"),
            _ => continue,
        };
        let columns = if numeric {
            group.numbers
        } else {
            group.columns
        };
        names.extend(columns.iter().map(|name| format!("{prefix}{name}")));
    }
    if names.is_empty() && !numeric {
        return row_groups(data);
    }
    names.truncate(MAX_NAMES);
    names
}

impl Group {
    /// Start with no selected fields. Useful for owners who want to pick by hand.
    pub fn empty(&self, title: &str) -> Show {
        Show {
            title: title.chars().take(80).collect(),
            kind: "auto".into(),
            rows: self.rows.clone(),
            columns: vec![],
            pick: vec![],
            goal: None,
        }
    }

    fn time(&self) -> Option<&String> {
        self.columns.iter().find(|c| time_key(c))
    }

    fn proposal(&self) -> Show {
        let mut layout = self.empty("Overview");
        if self.list
            && let Some(time) = self.time()
            && let Some(n) = self.numbers.iter().find(|n| *n != time)
        {
            layout.kind = "line".into();
            layout.columns = vec![time.clone(), n.clone()];
            layout.title = heading(n);
        } else if !self.list && !self.numbers.is_empty() {
            layout.kind = "figures".into();
            layout.columns = self.numbers.iter().take(MAX_COLUMNS).cloned().collect();
        } else {
            layout.columns = self.columns.iter().take(MAX_COLUMNS).cloned().collect();
        }
        layout
    }
}

/// Propose a reviewable selection, preferring time series over numeric summaries
/// and tables. No data fetching, model calls or persistence.
///
/// ```
/// use oxidt_genui::{inspect, suggest};
/// let data = serde_json::json!({"summary":{"visitors":42}});
/// let layout = suggest(&inspect(&data)).unwrap();
/// assert_eq!(layout.render(&data).unwrap().rows[0], ["42"]);
/// ```
pub fn suggest(schema: &[Group]) -> Option<Show> {
    schema
        .iter()
        .map(Group::proposal)
        .min_by_key(|s| match s.kind.as_str() {
            "line" => 0,
            "figures" => 1,
            _ => 2,
        })
}

fn words(s: &str) -> String {
    let words = s
        .split(|c: char| !c.is_alphanumeric())
        .filter(|w| !w.is_empty())
        .collect::<Vec<_>>();
    format!(" {} ", words.join(" ").to_lowercase())
}

fn match_group(
    group: &Group,
    name: &str,
    request: &str,
    goal: Option<Goal>,
) -> Option<(usize, Show)> {
    let named = request.contains(&words(name))
        || (!group.rows.is_empty() && request.contains(&words(&group.rows)));
    let mut fields = group
        .columns
        .iter()
        .filter_map(|c| request.find(&words(c)).map(|pos| (pos, c)))
        .collect::<Vec<_>>();
    fields.sort();
    if fields.is_empty() && !named {
        return None;
    }
    let mut show = group.empty(name);
    show.columns = fields
        .iter()
        .take(MAX_COLUMNS)
        .map(|(_, key)| (*key).clone())
        .collect();
    let table = request.contains(" table ");
    let trend = [" trend ", " over time ", " line ", " history ", " daily "]
        .iter()
        .any(|k| request.contains(k));
    let mut score = fields.len() * 4 + usize::from(named) * 2 + usize::from(!group.list);
    if goal.is_some()
        || [
            " metric ",
            " sparkline ",
            " percentage change ",
            " percent change ",
            " vs previous ",
        ]
        .iter()
        .any(|w| request.contains(w))
    {
        let metric = show
            .columns
            .iter()
            .find(|c| group.numbers.contains(c) && !time_key(c))
            .or_else(|| {
                if fields.is_empty() {
                    group.numbers.iter().find(|c| !time_key(c))
                } else {
                    None
                }
            })?;
        let mut columns = vec![metric.clone()];
        if group.list
            && let Some(time) = group.time()
        {
            score += 3;
            columns.insert(0, time.clone());
        }
        show.columns = columns;
        show.kind = "metric".into();
        show.goal = goal;
    } else if request.contains(" compare ") && group.list {
        score += 2;
        show.kind = "compare".into();
    } else if table && group.list {
        score += 2;
        show.kind = "table".into();
    } else if group.list && (trend || request.contains(" bar ")) {
        let label = if trend {
            group.time()
        } else {
            show.columns
                .iter()
                .chain(&group.columns)
                .find(|c| !group.numbers.contains(c))
        }?;
        let metric = show
            .columns
            .iter()
            .chain(&group.numbers)
            .find(|c| *c != label && group.numbers.contains(c))?;
        show.kind = if trend { "line" } else { "bar" }.into();
        show.columns = vec![label.clone(), metric.clone()];
        score += 3;
    }
    if show.columns.is_empty() {
        show.columns = group.columns.iter().take(3).cloned().collect()
    }
    if let ("line" | "bar" | "metric", [_, metric]) | (_, [metric]) =
        (show.kind.as_str(), show.columns.as_slice())
    {
        show.title = format!("{name} · {}", metric.replace('_', " "))
            .chars()
            .take(80)
            .collect();
    }
    Some((score, show))
}

/// Draft from local (source name, JSON) pairs. Each result references the
/// input index, so two sources can share a name. The host supplies stable IDs
/// only when it accepts a draft. The second return value lists unmatched clauses.
pub fn draft(prompt: &str, inputs: &[(&str, &Value)]) -> (Vec<(usize, Show)>, Vec<String>) {
    let schemas = inputs
        .iter()
        .map(|(_, data)| inspect(data))
        .collect::<Vec<_>>();
    let mut cards = Vec::new();
    let mut unmatched = Vec::new();
    let mut prompt = prompt
        .to_lowercase()
        .replace(" and then ", ";")
        .replace(" plus ", ";");
    // Keep "repository and status" together, split "trend and a table".
    for prefix in [
        "show ",
        "plot ",
        "a table",
        "a line",
        "a bar",
        "a chart",
        "a trend",
        "a metric",
        "a sparkline",
        "compare ",
        "table ",
        "graph ",
        "list ",
        "the trend",
    ] {
        prompt = prompt.replace(&format!(" and {prefix}"), &format!(";{prefix}"));
    }
    for (i, clause) in prompt
        .split([';', '\n'])
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .enumerate()
    {
        if i >= 12 {
            unmatched.push(clause.to_owned());
            continue;
        }
        let Ok(goal) = conversation::goal(clause) else {
            unmatched.push(clause.to_owned());
            continue;
        };
        let start = cards.len();
        let request = words(clause);
        let explicit = inputs
            .iter()
            .any(|(name, _)| request.contains(&words(name)));
        for (index, ((name, data), schema)) in inputs.iter().zip(&schemas).enumerate() {
            if explicit && !request.contains(&words(name)) {
                continue;
            }
            let best = schema
                .iter()
                .filter_map(|g| match_group(g, name, &request, goal))
                .filter(|(_, layout)| layout.render(data).is_ok())
                .max_by_key(|(score, _)| *score);
            if let Some((_, show)) = best {
                cards.push((index, show))
            }
        }
        if cards.len() == start {
            unmatched.push(clause.to_owned())
        }
    }
    (cards, unmatched)
}
