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
