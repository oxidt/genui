use oxidt_genui::{Decision, VaultRequest, composition::Node, form::Form, view::Show};

#[test]
fn interactive_cards_use_the_same_field_and_submission_validation() {
    let decision: Decision = r#"Card("Where?") { Button("Rome", reply) Button("Paris", reply) }"#
        .parse()
        .unwrap();
    assert_eq!(decision.choices(), ["Rome", "Paris"]);
    for bad in ["reply", "send", "approve"] {
        assert!(
            format!(r#"Card("Where?") {{ Button("Rome", reply) Button("Rome", {bad}) }}"#)
                .parse::<Decision>()
                .is_err()
        );
    }
    let form: Form =
        r#"Form("Trip") { Date("When") Multi("Travel", ["Bus","Train"]) Range("Days", 1, 5) }"#
            .parse()
            .unwrap();
    let mut pairs = vec![
        ("field_0".into(), "2028-02-29".into()),
        ("field_1".into(), "Bus".into()),
        ("field_2".into(), "4".into()),
    ];
    assert_eq!(form.submit(&pairs).unwrap().answers.len(), 3);
    pairs[2].1 = "7".into();
    assert!(form.submit(&pairs).is_err());
    assert!(r#"Form("X") { Range("Days", 5, 1) }"#.parse::<Form>().is_err());
}

#[test]
fn only_host_templates_can_request_a_vault_action() {
    let text = r#"Card("Connect GitHub") { Text("Connect your repository") Secret("Access token") Button("Connect", connect_github) }"#;
    let card = VaultRequest::parse(text, "connect_github").unwrap();
    assert_eq!(card.secret_label, "Access token");
    assert!(VaultRequest::parse(text, "connect_mail").is_err());
    assert!(
        VaultRequest::parse(
            &text.replace("token\"", "token\", \"value\""),
            "connect_github"
        )
        .is_err()
    );
    assert!(text.parse::<Node<Show>>().is_err());
    assert!(text.parse::<Decision>().is_err());
    assert!(text.replace("Card", "Form").parse::<Form>().is_err());
}

#[test]
fn refresh_is_atomic_and_ignores_out_of_order_or_unchanged_results() {
    use oxidt_genui::live::ReactiveLayout;
    use serde_json::json;
    let layout: Node<Show> = r#"Row { Figures("Open", open) Table("Tasks", name) from "/tasks" }"#
        .parse()
        .unwrap();
    let data = json!({"open":1,"tasks":[{"name":"Review"}]});
    let mut report = ReactiveLayout::new(layout.clone(), 1, &data).unwrap();
    let before = report.current().clone();
    assert!(report.refresh(2, &json!({"open":2})).is_err());
    assert_eq!(report.current(), &before);
    let next = json!({"open":2,"tasks":[{"name":"Edit"}],"private":"never shown"});
    assert!(report.refresh(2, &next).unwrap());
    assert!(!report.refresh(4, &next).unwrap());
    assert!(!report.refresh(3, &data).unwrap());
    assert_eq!(report.current(), &layout.bind(&next).unwrap());
    assert!(!json!(report.current()).to_string().contains("never shown"));
}

#[test]
fn interactive_prompt_examples_stay_valid() {
    let decision = Decision::prompt();
    decision[decision.find("Card(").unwrap()..]
        .parse::<Decision>()
        .unwrap();
    for guide in [Form::prompt(), Form::conditional_prompt()] {
        let form: Form = guide[guide.find("Form(").unwrap()..].parse().unwrap();
        assert_eq!(form.is_conditional(), guide == Form::conditional_prompt());
    }
}
