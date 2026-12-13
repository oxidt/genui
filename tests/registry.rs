use oxidt_genui::{Registry, composition::Node, view::Show};
use serde_json::json;

#[test]
fn auto_uses_only_selected_cells_and_falls_back_without_losing_rows() {
    for (fields, rows, expected) in [
        ("total", json!({"total":3,"private":"never"}), "figures"),
        (
            "day, total",
            json!([{"day":"Mon","total":1},{"day":"Tue","total":2}]),
            "line",
        ),
        (
            "city, total",
            json!([{"city":"A","total":2},{"city":"B","total":3}]),
            "bar",
        ),
        (
            "day, total",
            json!([{"day":"Mon","total":2},{"day":"Mon","total":3}]),
            "table",
        ),
        (
            "city, total",
            json!([{"city":"A","total":1},{"city":"B","total":"unknown"}]),
            "table",
        ),
    ] {
        let report = format!(r#"Auto("Summary", {fields})"#)
            .parse::<Node<Show>>()
            .unwrap()
            .bind(&rows)
            .unwrap();
        let Node::View(view) = report.root() else {
            panic!()
        };
        assert_eq!(view.kind, expected);
        assert_eq!(view.rows.len(), rows.as_array().map_or(1, Vec::len));
        assert!(!json!(report).to_string().contains("never"));
    }
}

#[test]
fn host_templates_are_scoped_and_stream_like_builtins() {
    let mut registry = Registry::default();
    let template =
        r#"Card("Week") { Table("Agenda", day, event) from "/items" Figures("Count", count) }"#;
    for name in ["Table", "Bad Name", "Secret", "Form", "Auto", "pay"] {
        assert!(registry.register(name, "/events", template).is_err());
    }
    registry.register("Calendar", "/events", template).unwrap();
    assert!(registry.register("Calendar", "/private", template).is_err());
    let text = r#"Row { Calendar("This week") from "/events" }"#;
    assert!(
        registry
            .prompt()
            .contains(r#"Calendar("Title") from "/events""#)
    );
    assert!(text.parse::<Node<Show>>().is_err());
    assert!(
        registry
            .parse(&text.replace("/events", "/private"))
            .is_err()
    );
    let data =
        json!({"events":{"count":1,"items":[{"day":"Mon","event":"School","private":"hidden"}]}});
    let report = registry.parse(text).unwrap().bind(&data).unwrap();
    let value = json!(report).to_string();
    assert!(value.contains("School") && value.contains("This week") && !value.contains("hidden"));
    let mut stream = registry.stream(data);
    assert!(stream.push(&text[..22]).unwrap().is_none());
    assert_eq!(stream.push(&text[22..]).unwrap().unwrap(), report);
    assert_eq!(stream.finish().unwrap(), report);
}
