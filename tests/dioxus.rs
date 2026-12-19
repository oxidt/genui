#![cfg(feature = "dioxus")]

use dioxus::{core::Mutation, prelude::*};
use oxidt_genui::{
    Decision,
    dioxus::{DecisionCard, FormCard},
    form::{Field, Form},
};

fn listeners(app: fn() -> Element, event: &str) -> usize {
    VirtualDom::new(app)
        .rebuild_to_vec()
        .edits
        .iter()
        .filter(|edit| matches!(edit, Mutation::NewEventListener { name, .. } if name == event))
        .count()
}

fn question() -> Decision {
    Decision::new("Route?".into(), vec!["Train".into(), "Bus".into()]).unwrap()
}

#[test]
fn only_active_decisions_register_reply_handlers() {
    assert_eq!(
        listeners(|| rsx! { DecisionCard { decision: question() } }, "click"),
        0
    );
    assert_eq!(
        listeners(
            || rsx! { DecisionCard { decision: question(), on_reply: |_| {} } },
            "click"
        ),
        2
    );
}

fn date() -> Form {
    Form::new(
        "When?".into(),
        vec![Field::Date {
            label: "Day".into(),
        }],
    )
    .unwrap()
}

#[test]
fn host_owned_post_forms_keep_control_of_submission() {
    assert_eq!(
        listeners(
            || rsx! { FormCard { form: date(), submit_label: "Send" } },
            "submit"
        ),
        0
    );
    assert_eq!(
        listeners(
            || rsx! { FormCard { form: date(), submit_label: "Send", on_submit: |_| {} } },
            "submit"
        ),
        1
    );
}

#[test]
fn builder_offers_an_editable_selection_and_a_suggestion() {
    fn app() -> Element {
        let data = std::rc::Rc::new(serde_json::json!({"day":"Mon","count":1}));
        let layout = oxidt_genui::inspect(&data)[0].empty("Daily");
        rsx! {oxidt_genui::dioxus::GenUIBuilder{ data,layout,onchange: |_| {} }}
    }
    assert_eq!(listeners(app, "input"), 1);
    assert_eq!(listeners(app, "change"), 4);
    assert_eq!(listeners(app, "click"), 1);
}
