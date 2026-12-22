use oxidt_genui::{
    composition::{LiveLayout, Node},
    view::Show,
};
use serde_json::json;

const LAYOUT: &str = r#"Card("A \"}Ü\"") {
    Row { Figures("First", count) from "/stats" Table("Second", label) }
    Stack { Grid { Compare("Third", name, cost) from "/plans" pick [2,0] } }
    Line("Fourth", day, orders) from "/daily"
}"#;

fn source() -> serde_json::Value {
    json!({
        "label": "Ready",
        "count": 999,
        "stats": {"count": 12},
        "plans": [
            {"name":"A","cost":1}, {"name":"B","cost":2}, {"name":"C","cost":3}
        ],
        "daily": [{"day":"Mon","orders":5},{"day":"Tue","orders":7}]
    })
}

#[test]
fn nested_fragments_only_reveal_complete_views() {
    let mut live = LiveLayout::new(source());
    let mut previews = vec![];
    for c in LAYOUT.chars() {
        if let Some(snapshot) = live.push(&c.to_string()).unwrap() {
            assert_eq!(snapshot.root().view_count(), previews.len() + 1);
            previews.push(snapshot);
        }
    }
    assert_eq!(previews.len(), 4);
    let first = r#"Card("A \"}Ü\"") { Row { Figures("First", count) from "/stats" } }"#;
    assert_eq!(
        previews[0],
        first
            .parse::<Node<Show>>()
            .unwrap()
            .bind(&source())
            .unwrap()
    );
    assert_eq!(live.finish().unwrap(), previews[3]);
}

#[test]
fn every_chunk_boundary_finishes_like_the_static_parser() {
    let expected = LAYOUT
        .parse::<Node<Show>>()
        .unwrap()
        .bind(&source())
        .unwrap();
    for (at, _) in LAYOUT.char_indices() {
        let mut live = LiveLayout::new(source());
        live.push(&LAYOUT[..at]).unwrap();
        live.push(&LAYOUT[at..]).unwrap();
        assert_eq!(live.finish().unwrap(), expected, "split at byte {at}");
    }
}

#[test]
fn optional_clauses_cannot_flash_unselected_rows() {
    let mut live = LiveLayout::new(source());
    for delta in [r#"Stack { Figures("A", count)"#, " fr", r#"om "/st"#] {
        assert!(live.push(delta).unwrap().is_none());
    }
    let one = live.push("ats\"").unwrap().unwrap();
    assert_eq!(one.root().view_count(), 1);
    for delta in [
        r#" Compare("B", name, cost) from "/plans""#,
        " pi",
        "ck [2,",
    ] {
        assert!(live.push(delta).unwrap().is_none());
    }
    let two = live.push("0]").unwrap().unwrap();
    let Node::Stack(children) = two.root() else {
        panic!()
    };
    let Node::View(view) = &children[1] else {
        panic!()
    };
    assert_eq!(view.rows, [["C", "3"], ["A", "1"]]);
    assert!(live.push(" }").unwrap().is_none());
    assert_eq!(live.finish().unwrap(), two);
}

#[test]
fn eof_seals_a_standalone_view_and_rejects_bad_endings() {
    let mut single = LiveLayout::new(source());
    assert!(single.push(r#"Table("A", label)"#).unwrap().is_none());
    assert_eq!(single.finish().unwrap().root().view_count(), 1);
    for tail in ["", " Ro", " } extra", " Form() }", " Row {} }"] {
        let mut live = LiveLayout::new(source());
        let first = live
            .push(r#"Row { Figures("A", count) from "/stats""#)
            .unwrap()
            .unwrap();
        assert!(live.push(tail).unwrap().is_none());
        assert!(live.finish().is_err());
        assert_eq!(first.root().view_count(), 1);
    }
}

#[test]
fn rejects_bad_data_and_oversized_deltas() {
    let mut live = LiveLayout::new(source());
    assert!(
        live.push(r#"Row { Figures("A", count) from "/stats""#)
            .unwrap()
            .is_some()
    );
    assert!(live.push(r#" Table("B", missing) }"#).is_err());
    assert!(live.finish().is_err());
    assert!(LiveLayout::new(source()).push(&" ".repeat(65537)).is_err());
}

#[test]
fn transport_carries_only_resolved_views() {
    let source = json!({"orders":[{"total":7,"unselected":"omitted"}]});
    let layout = r#"Row { Figures("Sales", total) from "/orders" }"#
        .parse::<Node<Show>>().unwrap().bind(&source).unwrap();
    let wire = serde_json::to_value(&layout).unwrap();
    assert_eq!(wire["row"][0]["view"]["rows"], json!([["7"]]));
    assert!(!wire.to_string().contains("omitted"));
    let fields = json!({"layout":wire});
    assert_eq!(
        oxidt_genui::Card::decode("layout", fields.as_object().unwrap()),
        Some(oxidt_genui::Card::Layout(layout))
    );
}

#[test]
fn a_target_split_across_fragments_is_never_shown_early() {
    let mut live = LiveLayout::new(source());
    for delta in [
        r#"Row { Metric("A", day, orders) from "/daily""#,
        " at_least 1",
        "00 ",
    ] {
        assert!(live.push(delta).unwrap().is_none(), "{delta}");
    }
    let shown = live.push("}").unwrap().unwrap();
    assert!(json!(shown).to_string().contains(r#""at_least":100.0"#));
    assert_eq!(live.finish().unwrap(), shown);
}

#[test]
fn a_finished_stream_names_the_field_at_fault() {
    let mut live = LiveLayout::new(source());
    live.push(r#"Line("Orders", day, ordrs)"#).unwrap();
    live.push(r#" from "/daily" "#).unwrap_err();
    let mut live = LiveLayout::new(source());
    live.push(r#"Table("Orders", dy)"#).unwrap();
    assert_eq!(
        live.finish().unwrap_err(),
        "A column names a field the rows do not have: dy. Available: count, label, stats/count"
    );
}
