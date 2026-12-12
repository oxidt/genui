use oxidt_genui::{
    live::{LiveView, Progress},
    view::{MAX_ROWS, Show, view},
};
use serde_json::json;

fn show(kind: &str) -> Show {
    serde_json::from_value(json!({
        "kind":kind, "title":"  Weekly  activity ", "columns":["day","stats/count"]
    }))
    .unwrap()
}

#[test]
fn live_snapshots_match_static_views_and_reject_late_rows() {
    let rows = [
        json!({"day":"Mon","stats":{"count":2}}),
        json!({"day":"Tue","stats":{"count":-3}}),
    ];
    for kind in ["line", "bar", "table"] {
        let mut live = LiveView::new(show(kind), rows.len()).unwrap();
        for (i, row) in rows.iter().enumerate() {
            live.push(row).unwrap();
            let source = serde_json::to_string(&rows[..=i]).unwrap();
            assert_eq!(live.view(), &view(&show(kind), &source).unwrap());
            assert_eq!(live.progress().done(), i + 1);
        }
        let last = live.view().clone();
        assert!(live.progress().complete());
        assert!(live.push(&rows[0]).is_err());
        assert_eq!(live.view(), &last);
    }
}

#[test]
fn a_bad_update_is_atomic_and_can_be_replaced() {
    let mut live = LiveView::new(show("line"), 2).unwrap();
    let row = json!({"day":"Mon","stats":{"count":2}});
    live.push(&row).unwrap();
    let before = live.view().clone();
    for invalid in [
        json!([]),
        json!({"day":"Tue"}),
        json!({"day":"Tue","stats":{"count":"NaN"}}),
    ] {
        assert!(live.push(&invalid).is_err());
        assert_eq!(live.view(), &before);
        assert_eq!(live.progress().percent(), 50);
    }
    live.push(&json!({"day":"Tue","stats":{"count":3}}))
        .unwrap();
    assert!(live.progress().complete());
}

#[test]
fn bounds_and_layouts_are_checked_before_the_first_update() {
    assert!(Progress::new(0, 0).is_err());
    assert!(Progress::new(3, 2).is_err());
    assert_eq!(Progress::new(0, 5).unwrap().percent(), 0);
    assert_eq!(Progress::new(2, 3).unwrap().percent(), 66);
    assert_eq!(
        Progress::new(usize::MAX, usize::MAX).unwrap().percent(),
        100
    );
    assert!(LiveView::new(show("bar"), MAX_ROWS + 1).is_err());
    assert!(LiveView::new(show("table"), 0).is_err());
    assert!(LiveView::new(show("compare"), 2).is_err());
    let mut request = show("line");
    request.columns.pop();
    assert!(LiveView::new(request, 3).is_err());
}

#[cfg(feature = "topcoat")]
#[tokio::test]
async fn progress_is_accessible_and_text_is_escaped() {
    use oxidt_genui::topcoat::progress_card;
    use topcoat::{context::Cx, view::ViewExt};
    let cx = Cx::new();
    let html = progress_card(
        &cx,
        "Report & notes".into(),
        "<step>".into(),
        Progress::new(1, 4).unwrap(),
    )
    .single()
    .await
    .unwrap()
    .render(&cx);
    for marker in [
        "<progress",
        "aria-label=\"Report &amp; notes\"",
        "value=\"1\"",
        "max=\"4\"",
        "25%",
        "&lt;step&gt;",
    ] {
        assert!(html.contains(marker), "{html}");
    }
}
