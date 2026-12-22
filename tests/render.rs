#![cfg(feature = "topcoat")]

use oxidt_genui::{
    Card,
    blocks::{Action, Block},
    topcoat::{block_card, connect_card, decision_card, view_card},
    view::{Show, View, view},
};
use serde_json::json;
use topcoat::{
    context::Cx,
    view::{ViewExt, view},
};

async fn html(card: View) -> String {
    let cx = Cx::new();
    view_card(&cx, card, |_, text| text.into(), str::to_owned)
        .single()
        .await
        .unwrap()
        .render(&cx)
}

#[tokio::test]
async fn each_view_survives_the_wire_and_renders_escaped_data() {
    let data = r#"[{"name":"<Jan>","temperature":-3},{"name":"Feb","temperature":6}]"#;
    for (kind, marker) in [
        ("table", "<td>-3</td>"),
        ("figures", "<svg"),
        ("bar", "width: 50.0%"),
        ("line", "<polyline"),
        ("compare", r#"<th class="font-semibold">Feb</th>"#),
    ] {
        let request = Show {
            kind: kind.into(),
            title: "Test <title>".into(),
            rows: String::new(),
            columns: vec!["name".into(), "temperature".into()],
            pick: vec![],
            goal: None,
        };
        let original = view(&request, data).unwrap();
        let fields = json!({"view": original});
        let Some(Card::View(received)) = Card::decode("view", fields.as_object().unwrap()) else {
            panic!("could not decode {kind}");
        };
        assert_eq!(received, original);
        let rendered = html(received).await;
        assert!(rendered.contains(marker), "{kind}: {rendered}");
        assert!(rendered.contains("Test &lt;title&gt;") && rendered.contains("&lt;Jan&gt;"));
        assert!(!rendered.contains("><Jan>"));
        if kind == "line" {
            assert!(rendered.contains("<title>&lt;Jan&gt;: -3</title>"));
        }
    }
}

#[tokio::test]
async fn unexpected_layouts_fall_back_to_the_received_cells() {
    for (kind, rows) in [
        ("bar", json!([["Task", "Ben"]])),
        ("line", json!([["Task", "NaN"]])),
        ("compare", json!([["Task"], []])),
        ("figures", json!([])),
        ("future", json!([["Task", "2"]])),
    ] {
        let card = json!({"kind": kind, "title": "Tasks", "columns": ["Title", "For"], "rows": rows, "more": 2});
        let rendered = html(serde_json::from_value(card).unwrap()).await;
        assert!(rendered.contains("<table") && rendered.contains("2 more not shown"));
        if kind == "bar" {
            assert!(rendered.contains("<td>Ben</td>"));
        }
    }
}

#[tokio::test]
async fn only_the_host_can_render_a_list_action() {
    let cx = Cx::new();
    let block: Block = serde_json::from_value(json!({
        "kind": "list", "title": "Trains", "groups": [{"day": "2026-11-16", "items": [
            {"time": "08:12", "title": "RE7", "status": "changed", "detail": "Platform 2",
             "badge": {"text":"+4", "tone":"bad"},
             "action": {"kind":"send", "label":"Later", "text":"Next train"}},
            {"title":"RE8","status":"cancelled"}
        ]}]
    }))
    .unwrap();
    let read = block_card(&cx, block.clone(), str::to_owned, str::to_owned, |_| ())
        .single()
        .await
        .unwrap()
        .render(&cx);
    for marker in ["RE7", "Platform 2", "+4", "Cancelled", "08:12"] {
        assert!(read.contains(marker));
    }
    assert!(!read.contains("Later") && !read.contains("Next train"));
    let active = block_card(&cx, block, str::to_owned, str::to_owned, |action| {
        let cx = &cx;
        view! { if let Action::Send { label, .. } = action { <button>(label)</button> } }
    })
    .single()
    .await
    .unwrap()
    .render(&cx);
    assert!(active.contains("<button>Later</button>"));
}

#[tokio::test]
async fn each_button_submits_only_its_visible_reply_and_history_has_no_buttons() {
    let cx = Cx::new();
    let fields = json!({"decision":{"title":"Which route?", "choices":["Train", "Bus & tram"]}});
    let Some(Card::Decision(decision)) = Card::decode("decision", fields.as_object().unwrap())
    else {
        panic!("missing decision");
    };
    let active = decision_card(&cx, decision.clone(), Some("Send a reply".into()))
        .single()
        .await
        .unwrap()
        .render(&cx);
    assert_eq!(active.matches("name=\"text\"").count(), 2);
    assert!(active.contains("value=\"Train\"") && active.contains(">Train</button>"));
    assert!(
        active.contains("value=\"Bus &amp; tram\"") && active.contains(">Bus &amp; tram</button>")
    );
    assert!(!active.contains("<input") && !active.contains("formaction"));
    let history = decision_card(&cx, decision, None)
        .single()
        .await
        .unwrap()
        .render(&cx);
    assert!(history.contains("Train") && !history.contains("<button"));
}

#[tokio::test]
async fn connections_are_host_links_and_never_model_cards_or_chat_inputs() {
    let cx = Cx::new();
    let payload = json!({"connect":{"service":"mail","url":"https://example.org"}});
    assert!(Card::decode("connect", payload.as_object().unwrap()).is_none());
    for name in ["mail", "calendar", "unknown"] {
        let html = connect_card(&cx, name, "main", str::to_owned)
            .single()
            .await
            .unwrap()
            .render(&cx);
        if name == "unknown" {
            assert!(html.is_empty());
            continue;
        }
        assert!(html.contains(&format!(
            "/connections?add={name}&amp;account=new&amp;chat=main#guide"
        )));
        assert!(!html.contains("<form") && !html.contains("<input"));
    }
}

#[tokio::test]
async fn metric_labels_are_escaped_and_thresholds_have_text() {
    let show: Show = serde_json::from_value(
        json!({"kind":"metric","columns":["day","hits"],"title":"Visits","goal":{"at_least":10}}),
    )
    .unwrap();
    let result = html(
        show.render(&json!([{"day":"<prev>","hits":4},{"day":"now","hits":6}]))
            .unwrap(),
    )
    .await;
    for marker in [
        "&lt;prev&gt;",
        "Off target",
        "text-error",
        "+2 (+50.0%)",
        "<polyline",
    ] {
        assert!(result.contains(marker), "{result}");
    }
    let single = html(show.render(&json!([{"day":"now","hits":10}])).unwrap()).await;
    assert!(single.contains("On target") && !single.contains("<polyline"));
}
