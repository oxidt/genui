use oxidt_genui::{Card, form::Form};
use serde_json::Value;

#[test]
fn shared_swift_card_examples_decode() {
    let cards: Vec<Value> = serde_json::from_str(include_str!("fixtures/cards.json")).unwrap();
    for card in cards {
        let map = card.as_object().unwrap();
        let kind = map.keys().next().unwrap();
        if kind == "form" {
            let form: Form = serde_json::from_value(map[kind].clone()).unwrap();
            assert!(form.is_conditional());
        } else {
            assert!(Card::decode(kind, map).is_some());
        }
    }
}
