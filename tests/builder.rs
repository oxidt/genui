use oxidt_genui::{builder::draft, inspect, suggest, view::Show};
use serde_json::json;

#[test]
fn stored_selections_read_only_the_chosen_fields_on_refresh() {
    let source = json!({"report":{"views":10,"token":"not a metric"}});
    let schema = inspect(&source);
    let layout = suggest(&schema).unwrap();
    assert_eq!(layout.kind, "figures");
    assert_eq!(layout.columns, ["views"]);
    let saved = serde_json::to_value(&layout).unwrap();
    assert_eq!(
        saved,
        json!({"kind":"figures","rows":"/report","title":"Overview","columns":["views"]})
    );
    let restored: Show = serde_json::from_value(saved).unwrap();
    assert_eq!(
        restored
            .render(&json!({"report":{"views":20,"new":77}}))
            .unwrap()
            .rows[0],
        ["20"]
    );
    assert!(restored.render(&json!({"report":{"new":77}})).is_err());
    assert!(
        restored
            .render(&json!({"report":{"views":{"private":1}}}))
            .is_err()
    );
}

#[test]
fn handles_nested_pointer_segments_and_incomplete_rows() {
    let data =
        json!({"a/b":[{"obj":{"~v":5},"only_first":1,"day":"Mon"},{"obj":{"~v":3},"day":"Tue"}]});
    let schema = inspect(&data);
    assert_eq!(schema[0].rows, "/a~1b");
    assert!(!schema[0].columns.contains(&"only_first".to_owned()));
    let layout = suggest(&schema).unwrap();
    assert_eq!(layout.columns, ["day", "obj/~0v"]);
    assert_eq!(layout.render(&data).unwrap().rows[1], ["Tue", "3"]);
    assert!(suggest(&inspect(&json!({"list":[]}))).is_none());
}

#[test]
fn suggests_a_time_series_and_leaves_manual_selection_empty() {
    let data = json!({"summary":{"n":3},"series":[{"bucket":"Mon","visitors":2},{"bucket":"Tue","visitors":1}]});
    let schema = inspect(&data);
    assert!(schema[0].empty("Daily").columns.is_empty());
    let layout = suggest(&schema).unwrap();
    assert_eq!(layout.kind, "line");
    assert_eq!(layout.rows, "/series");
    assert_eq!(
        layout.render(&data).unwrap().columns,
        ["Bucket", "Visitors"]
    );
}

#[test]
fn local_drafts_only_reference_supplied_inputs_and_report_unmatched_clauses() {
    let counts = json!({"summary":{"visitors":5},"series":[{"day":"Mon","visitors":2},{"day":"Tue","visitors":3}]});
    let jobs = json!([{"name":"A","state":"done","timestamp":3,"count":5}]);
    let (cards, missing) = draft(
        "Show the visitors trend and a table of name and state; show summary visitors; account online today",
        &[("Traffic", &counts), ("Jobs", &jobs)],
    );
    assert_eq!(cards.len(), 3);
    assert_eq!((cards[0].0, cards[0].1.kind.as_str()), (0, "line"));
    assert_eq!(cards[1].0, 1);
    assert_eq!(cards[1].1.columns, ["name", "state"]);
    assert_eq!(cards[2].1.rows, "/summary");
    assert_eq!(missing, ["account online today"]);
}
