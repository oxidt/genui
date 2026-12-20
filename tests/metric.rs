use oxidt_genui::{
    metric::Goal,
    view::{MAX_ROWS, View},
};

fn metric(columns: &[&str], rows: &[&[&str]]) -> View {
    View {
        kind: "metric".into(),
        title: "Visitors".into(),
        columns: columns.iter().map(|c| c.to_string()).collect(),
        rows: rows
            .iter()
            .map(|r| r.iter().map(|c| c.to_string()).collect())
            .collect(),
        more: 0,
        icons: vec![],
        goal: None,
    }
}

#[test]
fn metric_refuses_views_it_cannot_read() {
    assert!(metric(&["a"], &[&["1"]]).metric().is_some());

    let mut other = metric(&["a"], &[&["1"]]);
    other.kind = "table".into();
    assert_eq!(other.metric(), None);

    assert_eq!(metric(&[], &[&[]]).metric(), None);
    assert_eq!(metric(&["a", "b", "c"], &[&["1", "2", "3"]]).metric(), None);
    assert_eq!(metric(&["a"], &[]).metric(), None);
    assert_eq!(metric(&["a", "b"], &[&["1", "2"], &["3"]]).metric(), None);
    assert_eq!(metric(&["a"], &[&["1"], &["soon"]]).metric(), None);
    assert_eq!(metric(&["a"], &[&["1"], &[""]]).metric(), None);

    let mut many = metric(&["a"], &[]);
    many.rows = vec![vec!["1".to_string()]; MAX_ROWS];
    assert!(many.metric().is_some());
    many.rows.push(vec!["1".into()]);
    assert_eq!(many.metric(), None);

    for goal in [
        Goal::AtLeast(f64::NAN),
        Goal::AtMost(f64::INFINITY),
        Goal::AtLeast(f64::NEG_INFINITY),
    ] {
        let mut view = metric(&["a"], &[&["1"]]);
        view.goal = Some(goal);
        assert_eq!(view.metric(), None);
    }
}

#[test]
fn one_reading_has_no_change_and_two_columns_read_the_last() {
    let m = metric(&["day", "hits"], &[&["mon", "7"]]).metric().unwrap();
    assert_eq!(m.values, [7.]);
    assert_eq!((m.change, m.percent), (None, None));

    let m = metric(&["day", "hits"], &[&["1", "4"], &["2", "5"]])
        .metric()
        .unwrap();
    assert_eq!(m.values, [4., 5.]);
}

/// Found by `tests/properties.rs`: serde_json's default float parser could
/// change a number's last digits, so a card or a saved target differed from
/// the JSON it came from.
#[test]
fn numbers_keep_every_digit() {
    let table: oxidt_genui::view::Show = serde_json::from_value(
        serde_json::json!({"kind": "table", "title": "T", "columns": ["n"]}),
    )
    .unwrap();
    let shown = oxidt_genui::view::view(&table, r#"{"n": 25.915686274509802}"#).unwrap();
    assert_eq!(shown.rows, [["25.915686274509802"]]);
    let target = Goal::AtMost(214592.70242670726);
    let saved = serde_json::to_string(&target).unwrap();
    assert_eq!(serde_json::from_str::<Goal>(&saved).unwrap(), target);
}
