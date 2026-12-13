use oxidt_genui::{Card, form::Form};
use serde_json::json;

fn sample() -> Form {
    serde_json::from_value(json!({
        "title":"Plan <lunch>",
        "fields":[
            {"kind":"date", "label":"Day"},
            {"kind":"multi", "label":"Menu", "choices":["Fish & chips", "Tofu", "Salad"]},
            {"kind":"range", "label":"Guests", "min":1, "max":8}
        ]
    }))
    .unwrap()
}

fn answers() -> Vec<(String, String)> {
    [
        ("field_0", "2028-02-29"),
        ("field_1", "Salad"),
        ("field_1", "Fish & chips"),
        ("field_2", "8"),
    ]
    .map(|(k, v)| (k.into(), v.into()))
    .to_vec()
}

#[test]
fn definitions_are_bounded_and_host_only() {
    let date = json!({"kind":"date","label":"Day"});
    for fields in [
        json!([]),
        json!([date, date]),
        json!([{"kind":"date","label":"Day","name":"text"}]),
        json!([{"kind":"password","label":"Password"}]),
        json!([{"kind":"multi","label":"Meal","choices":["A","A"]}]),
        json!([{"kind":"multi","label":"Meal","choices":["A","/clear"]}]),
        json!([{"kind":"range","label":"Guests","min":1,"max":1}]),
    ] {
        assert!(serde_json::from_value::<Form>(json!({"title":"Plan","fields":fields})).is_err());
    }
    let payload = json!({"form":sample()});
    assert!(Card::decode("form", payload.as_object().unwrap()).is_none());
}

#[test]
fn a_reply_preserves_types_and_display_order() {
    let form: Form = serde_json::from_value(json!(sample())).unwrap();
    let submission = form.submit(&answers()).unwrap();
    assert_eq!(
        json!(submission.answers),
        json!([
            {"label":"Day", "value":"2028-02-29"},
            {"label":"Menu", "value":["Fish & chips","Salad"]},
            {"label":"Guests", "value":8}
        ])
    );
}

#[test]
fn only_real_dates_and_declared_options_and_ranges_are_accepted() {
    let form = sample();
    for (index, bad) in [
        (0, "1900-02-29"),
        (0, "0000-01-01"),
        (0, "2026-04-31"),
        (0, "2026-2-2"),
        (0, "2026-01-00"),
        (0, "2026-13-01"),
        (0, "2026-01-💬"),
        (1, "Other"),
        (1, "Fish & chips"),
        (3, "0"),
        (3, "9"),
        (3, "1.5"),
    ] {
        let mut pairs = answers();
        pairs[index].1 = bad.into();
        assert!(form.submit(&pairs).is_err(), "{bad}");
    }
    for name in ["field_0", "field_1", "field_2"] {
        let mut pairs = answers();
        pairs.retain(|(k, _)| k != name);
        assert!(form.submit(&pairs).is_err());
    }
    for name in ["field_0", "field_2", "text"] {
        let mut pairs = answers();
        pairs.push((name.into(), "1".into()));
        assert!(form.submit(&pairs).is_err());
    }
}

#[cfg(feature = "topcoat")]
#[tokio::test]
async fn rendered_fields_and_receipt_are_escaped_and_only_the_form_can_submit() {
    use oxidt_genui::topcoat::{form_card, submission_card};
    use topcoat::{context::Cx, view::ViewExt};
    let cx = Cx::new();
    let html = form_card(&cx, sample(), "Send".into())
        .single()
        .await
        .unwrap()
        .render(&cx);
    assert_eq!(html.matches("name=\"field_1\"").count(), 3);
    for marker in [
        "type=\"date\"",
        "type=\"range\"",
        "type=\"checkbox\"",
        "type=\"submit\"",
        "Fish &amp; chips",
    ] {
        assert!(html.contains(marker), "{html}");
    }
    assert!(!html.contains("<form") && !html.contains("formaction"));
    let sent = sample().submit(&answers()).unwrap();
    let receipt = submission_card(&cx, sent)
        .single()
        .await
        .unwrap()
        .render(&cx);
    assert!(!receipt.contains("<input") && !receipt.contains("<button"));
    for marker in [
        "Plan &lt;lunch&gt;",
        "2028-02-29",
        "Fish &amp; chips, Salad",
        ">8<",
    ] {
        assert!(receipt.contains(marker), "{receipt}");
    }
}

#[test]
fn conditional_fields_validate_the_whole_chain_and_reject_hidden_answers() {
    let form: Form = r#"Form("Trip") {
        Multi("Travel", ["Bus","Train"])
        Multi("Ticket", ["Single","Return"]) when("Travel","Train")
        Date("Back") when("Ticket","Return")
    }"#
    .parse()
    .unwrap();
    let mut pairs = vec![("field_0".into(), "Bus".into())];
    assert_eq!(form.submit(&pairs).unwrap().answers.len(), 1);
    pairs.push(("field_1".into(), "Return".into()));
    assert!(form.submit(&pairs).is_err());
    pairs[0].1 = "Train".into();
    assert!(form.submit(&pairs).is_err());
    pairs.push(("field_2".into(), "2030-01-02".into()));
    assert_eq!(form.submit(&pairs).unwrap().answers.len(), 3);
    pairs[1].1 = "Single".into();
    assert!(form.submit(&pairs).is_err());
    let mut json = json!(form);
    assert_eq!(serde_json::from_value::<Form>(json.clone()).unwrap(), form);
    json["conditions"][0]["source"] = json!(1);
    assert!(serde_json::from_value::<Form>(json).is_err());
    for clause in [
        r#"when("Unknown","Train")"#,
        r#"when("Travel","Car")"#,
        r#"when("Days","3")"#,
        r#"when("Travel","Bus") when("Travel","Train")"#,
    ] {
        assert!(
            format!(
                r#"Form("Test") {{ Multi("Travel",["Bus","Train"]) Range("Days",1,5) {clause} }}"#
            )
            .parse::<Form>()
            .is_err()
        );
    }
}
