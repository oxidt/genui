use dioxus::prelude::*;
use oxidt_genui::{
    Decision,
    blocks::Block,
    composition::Composition,
    dioxus::*,
    form::{Form, Submission},
    live::Progress,
    topcoat::*,
    view::View,
};
use serde::Deserialize;
use topcoat::{context::Cx, view::ViewExt};

#[derive(Clone, Copy, Default, Deserialize)]
pub struct Renderer {
    #[serde(default)]
    pub dioxus: bool,
}

// Both renderers receive the same validated inputs, including each streamed frame.
pub enum PreviewCard {
    Progress(String, String, Progress),
    View(View),
    Composition(Composition),
    Block(Block),
    Decision(Decision),
    Form(Form),
    Submission(Submission),
    Connection(String),
    Vault(oxidt_genui::VaultRequest),
}

impl PreviewCard {
    pub async fn render(self, renderer: Renderer) -> String {
        const REPLY: &str = "Choose a reply";
        const SUBMIT: &str = "Submit";
        if renderer.dioxus {
            return dioxus_ssr::render_element(match self {
                Self::Composition(composition) => rsx! {
                    CompositionCard { composition }
                },
                Self::View(view) => rsx! {
                    ViewCard { view }
                },
                Self::Block(block) => rsx! {
                    BlockCard { block }
                },
                Self::Decision(decision) => {
                    rsx! {
                        DecisionCard { decision, reply_label: REPLY.to_string() }
                    }
                }
                Self::Form(form) => rsx! {
                    FormCard { form, submit_label: SUBMIT }
                },
                Self::Submission(submission) => rsx! {
                    SubmissionCard { submission }
                },
                Self::Progress(title, detail, progress) => {
                    rsx! {
                        ProgressCard { title, detail, progress }
                    }
                }
                Self::Vault(request) => rsx! { VaultCard { request } },
                Self::Connection(service) => rsx! {
                    ConnectCard { service, chat: "main" }
                },
            });
        }
        let cx = Cx::new();
        let card = match self {
            Self::Composition(composition) => {
                composition_card(&cx, composition, |_, text| text.into(), str::to_owned)
            }
            Self::View(view) => view_card(&cx, view, |_, text| text.into(), str::to_owned),
            Self::Block(block) => block_card(&cx, block, str::to_owned, str::to_owned, |_| ()),
            Self::Decision(decision) => decision_card(&cx, decision, Some(REPLY.into())),
            Self::Form(form) => form_card(&cx, form, SUBMIT.into()),
            Self::Submission(submission) => submission_card(&cx, submission),
            Self::Progress(title, detail, progress) => progress_card(&cx, title, detail, progress),
            Self::Vault(request) => vault_card(&cx, request),
            Self::Connection(service) => connect_card(&cx, &service, "main", str::to_owned),
        };
        card.single().await.unwrap().render(&cx)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use oxidt_genui::view::Show;
    use serde_json::json;

    #[test]
    fn dioxus_history_and_unapproved_actions_are_read_only() {
        let decision = Decision::new("Route?".into(), vec!["Bus".into(), "Rail".into()]).unwrap();
        let block: Block = serde_json::from_value(json!({
            "kind":"list","title":"Routes","groups":[{"items":[{"title":"Train",
                "action":{"kind":"send","label":"Later","text":"Next train"}}]}]
        }))
        .unwrap();
        let html = dioxus_ssr::render_element(rsx! {
            DecisionCard { decision }
            BlockCard { block }
            ConnectCard { service: "unknown", chat: "main" }
        });
        assert!(html.contains("Bus") && html.contains("Train"));
        for marker in ["<button", "Later", "Next train", "/connections"] {
            assert!(!html.contains(marker), "{html}");
        }
    }

    #[test]
    fn dioxus_malformed_charts_fall_back_to_escaped_table_cells() {
        let view: View = serde_json::from_value(json!({
            "kind":"line","title":"Tasks","columns":["Name","Count"],
            "rows":[["<item>", "NaN"]], "more":2
        }))
        .unwrap();
        let html = dioxus_ssr::render_element(rsx! {
            ViewCard { view }
        });
        assert!(html.contains("<table") && html.contains("2 more not shown"));
        assert!(html.contains("item") && !html.contains("<item>") && !html.contains("<svg"));
    }

    // The app formats every cell with its column heading. Charts and sorting keep the source text.
    fn shown(column: &str, text: &str) -> String {
        match column {
            "Price" => format!("{text} EUR"),
            _ => text.to_uppercase(),
        }
    }

    // A callback needs a running component.
    #[component]
    fn Formatted(view: View) -> Element {
        rsx! {
            ViewCard { view, format_cell: |(column, text): (String, String)| shown(&column, &text) }
        }
    }

    async fn both(kind: &str) -> [String; 2] {
        let show: Show = serde_json::from_value(json!({
            "kind": kind, "title": "Costs", "columns": ["day", "price"],
            "goal": (kind == "metric").then(|| json!({"at_most": 9}))
        }))
        .unwrap();
        let data = json!([{"day":"Mon","price":1234.5},{"day":"Tue","price":8}]);
        let view = show.render(&data).unwrap();
        let cx = Cx::new();
        let topcoat = view_card(&cx, view.clone(), shown, str::to_owned)
            .single()
            .await
            .unwrap()
            .render(&cx);
        let mut dom = VirtualDom::new_with_props(Formatted, FormattedProps { view });
        dom.rebuild_in_place();
        let dioxus = dioxus_ssr::render(&dom);
        [topcoat, dioxus]
    }

    #[tokio::test]
    async fn both_renderers_format_each_column_and_keep_the_source_number() {
        for (kind, markers) in [
            ("table", &[">MON</td>", r#"data-value="1234.5""#][..]),
            ("line", &["MON: 1234.5 EUR", r#"data-value="1234.5""#]),
            ("bar", &["MON: 1234.5 EUR"]),
            ("compare", &["MON</th>", "1234.5 EUR</td>"]),
            (
                "metric",
                &[">8 EUR<", "vs MON · 1234.5 EUR", "≤ 9 EUR", "TUE"],
            ),
        ] {
            for html in both(kind).await {
                for marker in markers {
                    assert!(html.contains(marker), "{kind}: {marker} missing in {html}");
                }
                assert!(!html.contains(">Mon<"), "{kind}: {html}");
            }
        }
    }
}
