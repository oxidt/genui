use oxidt_genui::{Decision, Registry, ValidationError, form::Form};
use serde_json::json;

#[test]
fn syntax_locations_match_legacy_messages_without_echoing_input() {
    let registry = Registry::default();
    let input = "Row {\n  Unknown(\"private\") }";
    let error = registry.resolve(input, &json!({})).unwrap_err();
    assert!(matches!(error, ValidationError::Syntax {line: 2, column, ..} if column > 1));
    assert_eq!(error.to_string(), registry.parse(input).unwrap_err());
    for diagnostic in [
        error,
        Form::parse_checked(input).unwrap_err(),
        Decision::parse_checked(input).unwrap_err(),
    ] {
        let wire = json!(diagnostic);
        assert_eq!(wire["stage"], "syntax");
        assert!(!wire.to_string().contains("private"));
    }
}

#[test]
fn binding_failure_is_distinct_and_a_corrected_layout_resolves() {
    let source = json!({"count":7, "other":"private"});
    let registry = Registry::default();
    let error = registry
        .resolve(r#"Figures("private", missing)"#, &source)
        .unwrap_err();
    assert_eq!(json!(error)["stage"], "binding");
    assert!(!json!(error).to_string().contains("private"));
    assert!(
        registry
            .resolve(r#"Figures("Count", count)"#, &source)
            .is_ok()
    );
}

#[test]
fn a_missing_comma_names_the_fix_at_the_next_field() {
    let error = Registry::default()
        .parse(r#"Table("Tasks", task owner) from "/tasks""#)
        .unwrap_err();
    assert_eq!(
        error,
        "Line 1, column 21: Expected ',' between fields or ')' after the last field"
    );
}

#[test]
fn binding_errors_name_the_fault_and_what_the_data_offers() {
    let source = json!({
        "days": [{"day":"secret","total":7,"net amount":3,"by":{"web":1}}],
        "shop": {"name":"secret","price":{"total":5}}
    });
    for (layout, expected) in [
        (
            r#"Line("L", day, totl) from "/days""#,
            r#"A column names a field the rows do not have: totl. Available: day, "net amount", total, by/web"#,
        ),
        (
            r#"Line("L", total, day) from "/days""#,
            r#"The second column of a chart must hold numbers: day. Available: "net amount", total, by/web"#,
        ),
        (
            r#"Table("T", day) from "/week""#,
            r#"rows does not point at anything in the result: "/week". Available: "/days", "/shop", "/shop/price""#,
        ),
        (
            r#"Figures("F", name, missing) from "/shop""#,
            "A column names a field the rows do not have: missing. Available: name, price/total",
        ),
    ] {
        let error = Registry::default().resolve(layout, &source).unwrap_err();
        assert_eq!(error.to_string(), expected);
        assert!(!json!(error).to_string().contains("secret"));
    }
    // Forgetting `from` is the likely mistake when the top holds no fields.
    let listed = json!([{"day":"Mon"}]);
    let error = Registry::default()
        .resolve(r#"Table("T", day)"#, &json!({"days": listed}))
        .unwrap_err();
    assert_eq!(
        error.to_string(),
        r#"A column names a field the rows do not have: day. Available: "/days""#
    );
}

#[test]
fn binding_errors_list_a_limited_number_of_names() {
    let wide: serde_json::Map<_, _> = (0..90).map(|n| (format!("f{n}"), json!(n))).collect();
    let error = Registry::default()
        .resolve(r#"Figures("F", missing)"#, &json!(wide))
        .unwrap_err();
    assert_eq!(json!(error)["available"].as_array().unwrap().len(), 24);
}
