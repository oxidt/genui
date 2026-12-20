//! Seeded random and damaged layouts. A failure names the seed that reproduces it.
use oxidt_genui::{
    Decision, Registry, VaultRequest,
    composition::{Composition, Node},
    form::Form,
    view::{Show, View},
};
use serde_json::{Value, json};
use std::collections::HashSet;

/// SplitMix64, enough to vary the input without a dependency.
struct Random(u64);

impl Random {
    fn below(&mut self, limit: usize) -> usize {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        ((z ^ (z >> 31)) % limit as u64) as usize
    }

    fn pick<'a>(&mut self, items: &[&'a str]) -> &'a str {
        items[self.below(items.len())]
    }
}

/// Every scalar is distinct from the text a layout can contain.
fn source() -> Value {
    json!({
        "stats": {"count": 7001, "label": "cell-ready", "private": "cell-private"},
        "plans": [
            {"name":"cell-a","cost":7101}, {"name":"cell-b","cost":7102},
            {"name":"cell-c","cost":7103}
        ],
        "daily": [{"day":"cell-mon","orders":7201},{"day":"cell-tue","orders":7202}]
    })
}

fn scalars(value: &Value, found: &mut HashSet<String>) {
    match value {
        Value::Object(map) => map.values().for_each(|v| scalars(v, found)),
        Value::Array(items) => items.iter().for_each(|v| scalars(v, found)),
        Value::String(text) => _ = found.insert(text.clone()),
        other => _ = found.insert(other.to_string()),
    }
}

fn registry() -> Registry {
    let mut registry = Registry::default();
    registry
        .register("Agenda", "/daily", r#"Table("Agenda", day, orders)"#)
        .unwrap();
    registry
}

const TITLES: [&str; 5] = [
    r#""Sales""#,
    r#""A \"}Ü\"""#,
    r#"") { Row { Table(""#,
    r#""from \"/x\" pick [0]""#,
    r#""\u00e9 日本 🚲""#,
];

fn layout(random: &mut Random, depth: usize) -> String {
    let title = random.pick(&TITLES);
    let gap = random.pick(&[" ", "\n  ", "\t"]);
    if depth < 4 && (depth == 1 || random.below(3) == 0) {
        let group = match random.below(4) {
            0 => format!("Card({title})"),
            1 => "Row".into(),
            2 => "Stack".into(),
            _ => "Grid".into(),
        };
        let children: Vec<_> = (0..1 + random.below(3))
            .map(|_| layout(random, depth + 1))
            .collect();
        return format!("{group}{gap}{{{gap}{}{gap}}}", children.join(gap));
    }
    match random.below(8) {
        0 => format!("Figures({title}, count) from \"/stats\""),
        1 => format!("Table({title}, stats/label, \"stats/count\")"),
        2 => format!("Table({title}, day, orders){gap}from{gap}\"/daily\""),
        3 => format!("Line({title}, day, orders) from \"/daily\""),
        4 => format!("Bar({title}, name, cost) from \"/plans\""),
        5 => format!("Compare({title}, name, cost) from \"/plans\" pick [2, 0]"),
        6 => format!("Auto({title}, day, orders) from \"/daily\""),
        _ => format!("Agenda({title}) from \"/daily\""),
    }
}

/// Damage a layout the way a confused or malicious model might.
fn damage(random: &mut Random, text: &str) -> String {
    const SPLICES: [&str; 20] = [
        "{",
        "}",
        "(",
        ")",
        "\"",
        "\\",
        ",",
        "[",
        "]",
        "\0",
        "\u{202e}",
        "🚲",
        " from ",
        " pick ",
        "Row {",
        "Form(",
        "/private",
        "~1",
        "[99999999999999999999]",
        "<script>",
    ];
    let mut chars: Vec<char> = text.chars().collect();
    for _ in 0..1 + random.below(4) {
        let at = random.below(chars.len() + 1);
        let end = (at + random.below(12)).min(chars.len());
        match random.below(4) {
            0 => chars.truncate(at),
            1 => _ = chars.drain(at..end),
            2 => {
                let copy = chars[at..end].to_vec();
                chars.splice(at..at, copy);
            }
            _ => _ = chars.splice(at..at, random.pick(&SPLICES).chars()),
        }
    }
    chars.into_iter().collect()
}

fn views<'a>(node: &'a Node<View>, found: &mut Vec<&'a View>) {
    match node {
        Node::View(view) => found.push(view),
        Node::Card { children, .. }
        | Node::Row(children)
        | Node::Stack(children)
        | Node::Grid(children) => children.iter().for_each(|child| views(child, found)),
    }
}

fn all(report: &Composition) -> Vec<&View> {
    let mut found = vec![];
    views(report.root(), &mut found);
    found
}

/// Stream in random chunks. Previews come back with the final result.
fn stream(
    random: &mut Random,
    registry: &Registry,
    text: &str,
) -> (Vec<Composition>, Result<Composition, String>) {
    let mut live = registry.stream(source());
    let mut previews = vec![];
    let chars: Vec<char> = text.chars().collect();
    let mut rest = &chars[..];
    while !rest.is_empty() {
        let (chunk, tail) = rest.split_at((1 + random.below(9)).min(rest.len()));
        rest = tail;
        match live.push(&chunk.iter().collect::<String>()) {
            Ok(Some(report)) => previews.push(report),
            Ok(None) => {}
            Err(error) => return (previews, Err(error)),
        }
    }
    (previews, live.finish())
}

#[test]
fn any_chunking_streams_to_the_static_result() {
    let registry = registry();
    let mut accepted = 0;
    for seed in 0..3000 {
        let mut random = Random(seed);
        let text = layout(&mut random, 1);
        let Ok(expected) = registry.resolve(&text, &source()) else {
            continue;
        };
        accepted += 1;
        let (previews, result) = stream(&mut random, &registry, &text);
        assert_eq!(result.as_ref(), Ok(&expected), "seed {seed}: {text}");
        for preview in &previews {
            let shown = all(preview);
            assert_eq!(shown, all(&expected)[..shown.len()], "seed {seed}: {text}");
        }
    }
    assert!(accepted > 1500, "only {accepted} layouts were valid");
}

#[test]
fn damaged_layouts_never_panic_or_show_foreign_values() {
    let registry = registry();
    let mut allowed = HashSet::new();
    scalars(&source(), &mut allowed);
    let (mut accepted, mut rejected) = (0, 0);
    for seed in 0..20000 {
        let mut random = Random(seed);
        let text = layout(&mut random, 1);
        let text = damage(&mut random, &text);
        let expected = registry.resolve(&text, &source());
        let (previews, result) = stream(&mut random, &registry, &text);
        assert_eq!(result.ok(), expected.clone().ok(), "seed {seed}: {text}");
        match &expected {
            Ok(_) => accepted += 1,
            Err(_) => rejected += 1,
        }
        for report in previews.iter().chain(expected.as_ref().ok()) {
            for view in all(report) {
                for cell in view.rows.iter().flatten() {
                    assert!(allowed.contains(cell), "seed {seed}: {cell:?} in {text}");
                }
            }
        }
        // Text meant for another parser must fail cleanly too.
        let _ = text.parse::<Node<Show>>();
        let _ = Form::parse_checked(&text);
        let _ = Decision::parse_checked(&text);
    }
    assert!(accepted > 200 && rejected > 2000, "{accepted}/{rejected}");
}

#[test]
fn damaged_questions_never_panic() {
    const QUESTIONS: [&str; 3] = [
        r#"Card("Travel?") { Button("Train", reply) Button("Bus", reply) }"#,
        r#"Form("Trip") { Multi("Travel", ["Bus","Train"]) Range("Days", 1, 14)
            Date("Departure") when("Travel", "Train") }"#,
        r#"Card("Connect GitHub") { Text("Connect your repository")
            Secret("Access token") Button("Connect", connect_github) }"#,
    ];
    for seed in 0..10000 {
        let mut random = Random(seed);
        let question = random.pick(&QUESTIONS);
        let text = damage(&mut random, question);
        let _ = Form::parse_checked(&text);
        let _ = Decision::parse_checked(&text);
        let _ = VaultRequest::parse(&text, "connect_github");
        let _ = registry().parse(&text);
    }
}

#[test]
fn deep_nesting_fails_without_exhausting_the_stack() {
    for opening in ["Row {", "Card(\"A\") {", "Form(\"A\") {", "Multi(\"A\", ["] {
        let text = opening.repeat(64 * 1024 / opening.len());
        assert!(registry().parse(&text).is_err());
        assert!(Form::parse_checked(&text).is_err());
        assert!(Decision::parse_checked(&text).is_err());
        assert!(registry().stream(source()).push(&text).unwrap().is_none());
    }
}
