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
