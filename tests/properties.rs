//! Property tests over random JSON. A failure prints a shrunk input and an
//! `EPHYRA_REPLAY` line that reruns it.
use ephyra::{Config, GenExt, Report, Source, check, classify, cover};
use oxidt_genui::{
    Registry,
    builder::{Draft, draft},
    composition::Composition,
    inspect,
    live::{LiveView, ReactiveLayout},
    metric::Goal,
    suggest,
    view::{Show, View, view},
};
use serde_json::{Map, Value, json};
use std::{collections::HashSet, ops::ControlFlow, time::Duration};

type Visit<'a, T> = &'a mut dyn FnMut(T) -> ControlFlow<()>;

fn config() -> Config {
    Config::default()
        .tests(2_000)
        .budget(Duration::from_secs(20))
}

/// `cargo test -- --show-output` prints the report of a passing run.
fn finish(report: Report) {
    println!("{report}");
    report.assert_passed();
}

const KEYS: [&str; 16] = [
    "day",
    "date",
    "time",
    "count",
    "visitors",
    "name",
    "status",
    "price",
    "total_net",
    "a/b",
    "~x",
    "",
    "Day",
    "é",
    "1",
    "pick",
];

fn scalar(g: &mut Source) -> Value {
    match g.int(0..=9u8) {
        0 => Value::Null,
        1 => Value::Bool(g.bool()),
        2 | 3 => json!(g.int(-1_000..=1_000i64)),
        4 => json!(*g.pick(&[i64::MIN, i64::MAX, 0])),
        5 => json!(u64::MAX),
        6 => {
            let n = g.f64_bits();
            if n.is_finite() { json!(n) } else { json!(-0.0) }
        }
        7 => json!(*g.pick(&["12", "NaN", "inf", "1e999", " 3", "<b>x</b>", "", "日本"])),
        8 => json!("x".repeat(g.int(190..=210usize))),
        _ => json!(*g.pick(&["Mon", "Tue", "open", "closed", "2026-12-20"])),
    }
}

fn key(g: &mut Source) -> String {
    (*g.pick(&KEYS)).to_owned()
}

/// Rows share most keys and mostly keep one kind of value per key, so the
/// builder finds groups. Some rows miss a key or are not objects.
fn rows(g: &mut Source, depth: usize) -> Value {
    let keys: Vec<String> = (0..g.int(1..=4usize)).map(|_| key(g)).collect();
    let numeric: Vec<bool> = keys.iter().map(|_| g.bool_with(0.6)).collect();
    let count = g.int(0..=g.size().clamp(1, 60));
    (0..count)
        .map(|_| {
            if g.bool_with(0.03) {
                return scalar(g);
            }
            let mut row = Map::new();
            for (k, &n) in keys.iter().zip(&numeric) {
                if g.bool_with(0.95) {
                    let value = if n && g.bool_with(0.95) {
                        json!(g.int(-100..=10_000i64))
                    } else if depth > 0 && g.bool_with(0.1) {
                        object(g, depth - 1)
                    } else {
                        scalar(g)
                    };
                    row.insert(k.clone(), value);
                }
            }
            Value::Object(row)
        })
        .collect()
}

fn object(g: &mut Source, depth: usize) -> Value {
    let mut map = Map::new();
    for _ in 0..g.int(0..=5usize) {
        let value = match g.int(0..=5u8) {
            0 if depth > 0 => object(g, depth - 1),
            1 if depth > 0 => rows(g, depth - 1),
            _ => scalar(g),
        };
        map.insert(key(g), value);
    }
    Value::Object(map)
}

fn document(g: &mut Source) -> Value {
    if g.bool_with(0.1) {
        rows(g, 2)
    } else {
        object(g, 3)
    }
}

/// Drop elements and keys, then simplify what is left.
fn shrink_json(value: &Value, visit: Visit<'_, Value>) -> ControlFlow<()> {
    match value {
        Value::Array(items) => {
            for i in 0..items.len() {
                let mut fewer = items.clone();
                fewer.remove(i);
                visit(Value::Array(fewer))?;
            }
            for (i, item) in items.iter().enumerate() {
                shrink_json(item, &mut |smaller| {
                    let mut next = items.clone();
                    next[i] = smaller;
                    visit(Value::Array(next))
                })?;
            }
        }
        Value::Object(map) => {
            for k in map.keys() {
                let mut fewer = map.clone();
                fewer.remove(k);
                visit(Value::Object(fewer))?;
            }
            for (k, item) in map {
                shrink_json(item, &mut |smaller| {
                    let mut next = map.clone();
                    next.insert(k.clone(), smaller);
                    visit(Value::Object(next))
                })?;
            }
        }
        Value::Null => {}
        Value::Number(n) if n.as_i64() != Some(0) => visit(json!(0))?,
        _ => visit(Value::Null)?,
    }
    ControlFlow::Continue(())
}

/// The text a cell may hold: a scalar from the source, as `View` writes it.
fn cells(value: &Value, out: &mut HashSet<String>) {
    match value {
        Value::Object(map) => map.values().for_each(|v| cells(v, out)),
        Value::Array(items) => items.iter().for_each(|v| cells(v, out)),
        Value::Null => _ = out.insert(String::new()),
        Value::String(text) => _ = out.insert(text.chars().take(200).collect()),
        other => _ = out.insert(other.to_string()),
    }
}

fn assert_from_source(view: &View, data: &Value) {
    let mut allowed = HashSet::new();
    cells(data, &mut allowed);
    for cell in view.rows.iter().flatten() {
        assert!(allowed.contains(cell), "{cell:?} is not in the source");
    }
}

/// Saving and loading changes neither the selection nor what it renders.
fn assert_round_trip(show: &Show, data: &Value) {
    let shown = show
        .render(data)
        .expect("only rendered selections are saved");
    let saved = serde_json::to_string(show).unwrap();
    let loaded: Show = serde_json::from_str(&saved).unwrap();
    assert_eq!(&loaded, show, "{saved}");
    assert_eq!(loaded.render(data).as_ref(), Ok(&shown), "{saved}");
    let text = view(show, &data.to_string()).expect("the same JSON as text renders");
    assert_eq!(text.rows, shown.rows, "cells read from JSON text differ");
    let sent = serde_json::to_string(&shown).unwrap();
    assert_eq!(
        serde_json::from_str::<View>(&sent).unwrap(),
        shown,
        "{sent}"
    );
}

#[test]
fn every_found_field_and_suggestion_renders_from_the_source() {
    let documents = document.with_shrink(shrink_json);
    finish(check(&config(), documents, |data: Value| {
        let groups = inspect(&data);
        for group in &groups {
            for column in &group.columns {
                let mut table = group.empty("Field");
                table.kind = "table".into();
                table.columns = vec![column.clone()];
                let shown = table
                    .render(&data)
                    .unwrap_or_else(|e| panic!("{column:?} at {:?}: {e}", group.rows));
                assert_from_source(&shown, &data);
            }
        }
        let suggestion = suggest(&groups);
        cover(suggestion.is_some(), "suggests a view");
        if let Some(show) = suggestion {
            classify(true, show.kind.clone());
            let shown = show.render(&data).expect("a suggestion renders");
            assert_from_source(&shown, &data);
            assert_round_trip(&show, &data);
        }
    }));
}

const WORDS: [&str; 22] = [
    "show", "plot", "a", "table", "trend", "bar", "metric", "compare", "and", "and then", ";",
    "of", "with", "at least", "at most", "5", "1e400", "orders", "traffic", "it", "card 2", "last",
];

#[derive(Clone, Debug)]
struct Request {
    orders: Value,
    traffic: Value,
    prompt: Vec<String>,
    edit: Vec<String>,
}

fn words(g: &mut Source) -> Vec<String> {
    (0..g.int(0..=12usize))
        .map(|_| {
            if g.bool() {
                (*g.pick(&WORDS)).to_owned()
            } else {
                key(g)
            }
        })
        .collect()
}

/// Edit commands in the forms `Draft::refine` documents.
fn edits(g: &mut Source) -> Vec<String> {
    (0..g.int(1..=2usize))
        .map(|_| {
            let card = match g.int(0..=4u8) {
                0 => format!("card {}", g.int(0..=3u8)),
                1 => "it".to_owned(),
                2 => (*g.pick(&["first", "last", "second"])).to_owned(),
                _ => key(g),
            };
            let request = words(g).join(" ");
            match g.int(0..=7u8) {
                0 => format!("add {request}"),
                1 => format!("remove {card}"),
                2 => format!("remove the target from {card}"),
                3 => format!(
                    "move {card} to the {}",
                    g.pick(&["top", "bottom", "middle"])
                ),
                4 => format!(
                    "rename {card} to {}",
                    g.pick(&["Sales", "\"Ü\"", "", "日本 🚲"])
                ),
                5 => format!(
                    "make {card} a {}",
                    g.pick(&[
                        "table",
                        "bar",
                        "line",
                        "metric",
                        "compare",
                        "sparkline",
                        "pie"
                    ])
                ),
                6 => format!(
                    "set {card} to at {} {}",
                    g.pick(&["least", "most"]),
                    g.int(-5..=500i32)
                ),
                _ => format!("replace {card} with {request}"),
            }
        })
        .collect()
}

fn request(g: &mut Source) -> Request {
    Request {
        orders: document(g),
        traffic: document(g),
        prompt: words(g),
        edit: edits(g),
    }
}

fn shrink_request(r: &Request, visit: Visit<'_, Request>) -> ControlFlow<()> {
    for field in 0..2 {
        let text = if field == 0 { &r.prompt } else { &r.edit };
        for i in 0..text.len() {
            let mut next = r.clone();
            let words = if field == 0 {
                &mut next.prompt
            } else {
                &mut next.edit
            };
            words.remove(i);
            visit(next)?;
        }
    }
    shrink_json(&r.orders, &mut |orders| {
        visit(Request {
            orders,
            ..r.clone()
        })
    })?;
    shrink_json(&r.traffic, &mut |traffic| {
        visit(Request {
            traffic,
            ..r.clone()
        })
    })
}

fn assert_cards(cards: &[(usize, Show)], inputs: &[(&str, &Value)]) {
    for (index, show) in cards {
        let data = inputs[*index].1;
        let shown = show.render(data).expect("a draft card renders");
        assert_from_source(&shown, data);
        assert_round_trip(show, data);
    }
}

#[test]
fn drafts_and_edits_render_from_their_own_source() {
    let requests = request.with_shrink(shrink_request);
    finish(check(&config(), requests, |r: Request| {
        let inputs = [("orders", &r.orders), ("traffic", &r.traffic)];
        let (cards, _) = draft(&r.prompt.join(" "), &inputs);
        cover(!cards.is_empty(), "drafts a card");
        assert_cards(&cards, &inputs);
        let start = Draft {
            cards,
            focus: Some(0),
        };
        let edited = start.refine(&r.edit.join("; "), &inputs);
        cover(
            edited.as_ref().is_ok_and(|d| d != &start),
            "applies an edit",
        );
        if let Ok(next) = edited {
            assert_cards(&next.cards, &inputs);
        }
    }));
}

#[test]
fn saved_selections_load_unchanged() {
    let shows = |g: &mut Source| {
        let goal = match g.int(0..=2u8) {
            0 => None,
            1 => Some(Goal::AtLeast(g.f64_bits())),
            _ => Some(Goal::AtMost(g.f64() * 1e6)),
        };
        Show {
            kind: (*g.pick(&["auto", "metric", "metric", "metric", "table", "line"])).into(),
            title: (*g.pick(&["Sales", "  A\n b ", "日本 🚲", "\"}"])).into(),
            rows: (*g.pick(&["/daily", "/stats"])).into(),
            columns: (0..g.int(1..=2usize))
                .map(|_| (*g.pick(&["day", "orders", "count"])).to_owned())
                .collect(),
            pick: vec![],
            goal,
        }
    };
    let data = json!({
        "daily": [{"day": "Mon", "orders": 3}, {"day": "Tue", "orders": 4.25}],
        "stats": {"count": 7, "day": "Wed", "orders": 0.1}
    });
    finish(check(&config(), shows, |show: Show| {
        let rendered = show.render(&data).is_ok();
        cover(rendered && show.goal.is_some(), "a target renders");
        if rendered {
            assert_round_trip(&show, &data);
        }
    }));
}

#[derive(Clone, Debug)]
enum Step {
    Snapshot(u64, Value),
    Row(Value),
}

fn daily(g: &mut Source) -> Value {
    json!({"day": *g.pick(&["Mon", "Tue", "Wed"]), "stats": {"count": match g.int(0..=9u8) {
        0 => json!("soon"),
        1 => Value::Null,
        _ => json!(g.int(0..=3i64)),
    }}})
}

fn steps(g: &mut Source) -> Vec<Step> {
    (0..g.int(1..=30usize))
        .map(|_| match g.int(0..=2u8) {
            0 => Step::Snapshot(
                g.int(0..=12u64),
                json!({"daily": (0..g.int(0..=3usize)).map(|_| daily(g)).collect::<Vec<_>>()}),
            ),
            1 => Step::Row(daily(g)),
            _ => Step::Row(if g.bool() {
                json!([])
            } else {
                json!({"day": "Thu"})
            }),
        })
        .collect()
}

#[allow(clippy::ptr_arg, reason = "with_shrink passes the generated value")]
fn shrink_steps(s: &Vec<Step>, visit: Visit<'_, Vec<Step>>) -> ControlFlow<()> {
    for i in 0..s.len() {
        let mut fewer = s.clone();
        fewer.remove(i);
        visit(fewer)?;
    }
    ControlFlow::Continue(())
}

/// Updates change a card only when a newer snapshot or a new row allows it,
/// and the card always matches the last update that was accepted.
#[test]
fn live_updates_keep_the_last_accepted_state() {
    let registry = Registry::default();
    let layout = registry
        .parse(r#"Table("Daily", day, stats/count) from "/daily""#)
        .unwrap();
    let show: Show = serde_json::from_value(
        json!({"kind": "line", "title": "Daily", "columns": ["day", "stats/count"]}),
    )
    .unwrap();
    let total = 4;
    finish(check(
        &config(),
        steps.with_shrink(shrink_steps),
        |steps: Vec<Step>| {
            let first = json!({"daily": [{"day": "Mon", "stats": {"count": 1}}]});
            let mut reactive = ReactiveLayout::new(layout.clone(), 5, &first).unwrap();
            let (mut revision, mut card): (u64, Composition) = (5, reactive.current().clone());
            let mut live = LiveView::new(show.clone(), total).unwrap();
            let mut accepted: Vec<Value> = vec![];
            let mut changed = false;
            for step in steps {
                match step {
                    Step::Snapshot(next, data) => {
                        let result = reactive.refresh(next, &data);
                        let expected = if next <= revision {
                            Ok(false)
                        } else {
                            match layout.clone().bind(&data) {
                                Err(e) => Err(e),
                                Ok(bound) => {
                                    revision = next;
                                    let changed = bound != card;
                                    card = bound;
                                    Ok(changed)
                                }
                            }
                        };
                        changed |= result == Ok(true);
                        assert_eq!(result, expected, "revision {next} after {revision}");
                        assert_eq!(reactive.current(), &card);
                    }
                    Step::Row(row) => {
                        let mut rows = accepted.clone();
                        rows.push(row.clone());
                        let fits = accepted.len() < total && row.is_object();
                        let expected = view(&show, &Value::Array(rows).to_string());
                        let result = live.push(&row);
                        assert_eq!(result.is_ok(), fits && expected.is_ok(), "{row}");
                        if result.is_ok() {
                            accepted.push(row);
                            assert_eq!(Ok(live.view()), expected.as_ref());
                        }
                        assert_eq!(live.view().rows.len(), accepted.len());
                        assert_eq!(live.progress().done(), accepted.len());
                    }
                }
            }
            cover(changed, "a snapshot changes the card");
            cover(accepted.len() == total, "the live view completes");
        },
    ));
}
