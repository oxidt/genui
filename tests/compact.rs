use oxidt_genui::{composition::Node, view::Show};
use serde_json::json;

#[test]
fn model_examples_parse_and_bind_to_the_result() {
    let source = json!({
        "total": 7,
        "days": [{"day":"Mon","count":3},{"day":"Tue","count":4}],
        "plans": [{"name":"Basic","price":0},{"name":"Pro","price":5},{"name":"Team","price":9}]
    });
    let guide = oxidt_genui::prompt();
    let (_, examples) = guide.split_once("Examples (one per line):\n").unwrap();
    let counts: Vec<_> = examples
        .lines()
        .map(|line| {
            let layout: Node<Show> = line.parse().unwrap();
            layout.bind(&source).unwrap().root().view_count()
        })
        .collect();
    assert_eq!(counts, [3, 3]);
}

#[test]
fn compact_and_json_build_the_same_tree_and_bind_the_same_cells() {
    let compact: Node<Show> = r#"
        Card("München \"Q1\"") {
            Stack {
                Row { Figures("Sales", price/total) Table("Details", "item name", price/total) }
                Grid {
                    Line("Orders", day, orders) from "/days"
                    Bar("Orders", day, orders) from "/days"
                }
                Compare("Days", day, orders) from "/days" pick [2, 0]
            }
        }
    "#
    .parse()
    .unwrap();
    let expected: Node<Show> = serde_json::from_value(json!({
        "card":{"title":"München \"Q1\"","children":[{"stack":[
            {"row":[
                {"view":{"kind":"figures","title":"Sales","columns":["price/total"]}},
                {"view":{"kind":"table","title":"Details","columns":["item name","price/total"]}}
            ]},
            {"grid":[
                {"view":{"kind":"line","title":"Orders","columns":["day","orders"],"rows":"/days"}},
                {"view":{"kind":"bar","title":"Orders","columns":["day","orders"],"rows":"/days"}}
            ]},
            {"view":{"kind":"compare","title":"Days","columns":["day","orders"],"rows":"/days","pick":[2,0]}}
        ]}]}
    })).unwrap();
    let data = json!({"price":{"total":19},"item name":"Tea","days":[
        {"day":"Mon","orders":4},{"day":"Tue","orders":5},{"day":"Wed","orders":2}
    ]});
    assert_eq!(compact, expected);
    assert_eq!(compact.bind(&data).unwrap(), expected.bind(&data).unwrap());
}

#[test]
fn rejects_partial_unknown_and_executable_input() {
    for input in [
        "",
        "Row {}",
        "Stack {",
        r#"Card("Oops) { }"#,
        r#"Grid { Bar("A", a, b)"#,
        r#"Button("Go")"#,
        "Connect(mail)",
        "Form(password)",
        r#"Table("A", x); alert()"#,
        r#"Line("A", x,)"#,
        r#"Line("A", x, total())"#,
        r#"Table("A", x) from /a"#,
        r#"Table("A", a, b, c, d, e, f, g)"#,
        r#"Compare("A", x, y) pick [-1, 0]"#,
        r#"Compare("A", x, y) pick []"#,
        r#"Table("A", x) Table("B", y)"#,
    ] {
        assert!(input.parse::<Node<Show>>().is_err(), "{input}");
    }
    let error = "Row {\n  Line(\"€\", day, )\n}"
        .parse::<Node<Show>>()
        .unwrap_err();
    assert_eq!(error, "Line 2, column 18: Expected a field name");
}

#[test]
fn limits_apply_during_parsing_before_binding() {
    let leaf = r#"Table("A", x)"#;
    let group = |n| format!("Row {{ {} }}", leaf.repeat(n));
    assert!(group(31).parse::<Node<Show>>().is_ok());
    assert!(group(32).parse::<Node<Show>>().is_err());
    let nested = |n| format!("{}{leaf}{}", "Stack {".repeat(n), "}".repeat(n));
    assert!(nested(5).parse::<Node<Show>>().is_ok());
    assert!(nested(6).parse::<Node<Show>>().is_err());
}

#[test]
fn expressions_cannot_supply_data_or_bypass_view_validation() {
    for input in [
        r#"Figures("Amount", "999")"#,
        r#"Line("Orders", day)"#,
        r#"Line("Orders", day, amount)"#,
        r#"Table("Missing", day) from "/elsewhere""#,
    ] {
        let layout: Node<Show> = input.parse().unwrap();
        assert!(
            layout
                .bind(&json!({"day":"Mon","amount":"no number"}))
                .is_err()
        );
    }
}

#[test]
fn metrics_take_an_optional_target() {
    let data = json!({"days":[{"day":"Mon","total":8},{"day":"Tue","total":12}], "total": 3});
    let build = |input: &str| input.parse::<Node<Show>>().unwrap().bind(&data);
    for (input, goal) in [
        (r#"Metric("Orders", day, total) from "/days""#, json!(null)),
        (r#"Metric("Orders", total)"#, json!(null)),
        (
            r#"Metric("Orders", day, total) from "/days" at_least 10"#,
            json!({"at_least": 10.0}),
        ),
        (
            r#"Row { Metric("Orders", total) at_most 2.5 }"#,
            json!({"at_most": 2.5}),
        ),
    ] {
        let report = json!(build(input).unwrap());
        let view = report.pointer("/row/0/view").unwrap_or(&report["view"]);
        assert_eq!(view["kind"], "metric");
        assert_eq!(view["goal"], goal, "{input}");
    }
    for input in [
        r#"Metric("Orders", total) at_least"#,
        r#"Metric("Orders", total) at_least ten"#,
        r#"Metric("Orders", total) at_least 1e999"#,
        r#"Figures("Orders", total) at_least 10"#,
    ] {
        assert!(input.parse::<Node<Show>>().is_err(), "{input}");
    }
    assert!(build(r#"Metric("Orders", day, total, total) from "/days""#).is_err());
}
