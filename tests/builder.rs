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

#[test]
fn metric_reads_only_the_latest_window_and_never_invents_a_baseline() {
    use oxidt_genui::metric::Goal;
    let data = json!(
        (0..110)
            .map(|i| json!({"day":i, "hits":i, "hidden":"private"}))
            .collect::<Vec<_>>()
    );
    let (cards, missed) = draft("Show a hits sparkline at least 109", &[("Traffic", &data)]);
    assert!(missed.is_empty());
    let show = &cards[0].1;
    assert_eq!(show.goal, Some(Goal::AtLeast(109.)));
    assert!(show.goal.unwrap().met(109.));
    let view = show.render(&data).unwrap();
    assert_eq!(view.rows.len(), 50);
    assert_eq!(view.rows.first().unwrap(), &["60", "60"]);
    let m = view.metric().unwrap();
    assert_eq!(m.change, Some(1.));
    assert_eq!(m.percent, Some(1. / 108. * 100.));
    assert!(!serde_json::to_string(&view).unwrap().contains("hidden"));
    let series = |values: &[i32]| {
        show.render(&json!(
            values
                .iter()
                .map(|n| json!({"day":"x","hits":n}))
                .collect::<Vec<_>>()
        ))
        .unwrap()
        .metric()
        .unwrap()
    };
    assert_eq!(series(&[10]).change, None);
    assert_eq!(series(&[0, 10]).percent, None);
    assert_eq!(series(&[-10, -5]).percent, Some(50.));
    assert_eq!(series(&[10, 7]).percent, Some(-30.));
    assert!(show.render(&json!([{"day":"x","hits":"NaN"}])).is_err());
    assert!(
        draft("hits at most nope", &[("Traffic", &data)])
            .0
            .is_empty()
    );
}

#[test]
fn edits_keep_other_sources_and_roll_back_as_a_unit() {
    use oxidt_genui::{builder::Draft, metric::Goal};
    let visits = json!([{"day":"Mon","visitors":3},{"day":"Tue","visitors":7}]);
    let jobs = json!([{"name":"web","status":"green"},{"name":"api","status":"red"}]);
    let inputs = [("Visits", &visits), ("Builds", &jobs)];
    let initial = Draft::default()
        .refine(
            "Add a visitors trend and a table of name and status",
            &inputs,
        )
        .unwrap();
    assert_eq!(initial.cards.len(), 2);
    let replaced = initial
        .refine("Replace card 2 with a visitors metric", &inputs)
        .unwrap();
    assert_eq!(replaced.cards[0], initial.cards[0]);
    assert_eq!(replaced.cards[1].0, 0);
    assert_eq!(replaced.cards[1].1.kind, "metric");
    assert_eq!(replaced.focus, Some(1));
    let next = initial
        .refine(
            "Make the first a metric at most 5; rename it to Daily Visitors; move it to the bottom",
            &inputs,
        )
        .unwrap();
    assert_eq!(next.cards[0], initial.cards[1]);
    let no_target = next
        .refine("remove the target from card 2", &inputs)
        .unwrap();
    assert_eq!(no_target.cards.len(), 2);
    assert_eq!(no_target.cards[1].1.goal, None);
    assert_eq!(
        next.refine("Make visitors a table", &inputs).unwrap().cards[1]
            .1
            .kind,
        "table"
    );
    assert_eq!(next.cards[1].1.title, "Daily Visitors");
    assert_eq!(next.cards[1].1.goal, Some(Goal::AtMost(5.)));
    assert!(!next.cards[1].1.goal.unwrap().met(7.));
    assert_eq!(
        next.refine("make it a bar chart", &inputs).unwrap().cards[1]
            .1
            .goal,
        None
    );
    assert!(
        next.refine("remove card 1; make card 4 a table", &inputs)
            .is_err()
    );
    assert_eq!(next.cards.len(), 2);
    assert_eq!(
        next.refine("remove it", &inputs).unwrap().cards,
        vec![initial.cards[1].clone()]
    );
    assert!(initial.refine("add a made up number", &inputs).is_err());
    assert!(initial.refine("make card 2 a line", &inputs).is_err());
    assert!(initial.refine("remove card 0", &inputs).is_err());
    assert!(initial.refine("publish everything", &inputs).is_err());
}

#[test]
fn ambiguous_edits_leave_the_dashboard_alone() {
    use oxidt_genui::builder::Draft;
    let data = json!({"visitors":10});
    let inputs = [("Site A", &data), ("Site B", &data)];
    let both = Draft::default().refine("Add visitors", &inputs).unwrap();
    assert_eq!(both.cards.len(), 2);
    assert!(both.refine("remove visitors", &inputs).is_err());
    assert_eq!(draft("Site A visitors", &inputs).0.len(), 1);
}

#[test]
fn long_series_keep_the_latest_rows_and_suggestions_still_render() {
    let mut days: Vec<_> = (1..=90)
        .map(|n| json!({"day": format!("d{n}"), "orders": n}))
        .collect();
    let long = json!(days);
    let line = suggest(&inspect(&long)).unwrap();
    assert_eq!(line.kind, "line");
    let view = line.render(&long).unwrap();
    assert_eq!(
        (view.rows[0][0].as_str(), view.rows[49][0].as_str()),
        ("d41", "d90")
    );
    assert_eq!(view.more, 40);
    let mut table = line.clone();
    table.kind = "table".into();
    assert_eq!(table.render(&long).unwrap().rows[0][0], "d1");
    // A field missing from the rows a line shows is not offered.
    days[89] = json!({"day": "d90"});
    let gap = json!(days);
    assert_eq!(suggest(&inspect(&gap)).unwrap().columns, ["day"]);
    assert!(suggest(&inspect(&gap)).unwrap().render(&gap).is_ok());
}
