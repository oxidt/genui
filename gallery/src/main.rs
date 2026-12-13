mod render;
mod stream;

use axum::extract::Query;
use render::{PreviewCard, Renderer};

use axum::{
    Json, Router,
    http::StatusCode,
    response::Html,
    routing::{get, post},
};
use oxidt_genui::{
    Decision,
    blocks::Block,
    composition::Node,
    form::Form,
    view::{Show, view},
};
use oxidt_ui as _;
use serde::Deserialize;
use serde_json::Value;

// Only the gallery understands this envelope. Views start with a request and
// source data, and a connection is always a separate host-side preview.
#[derive(Deserialize)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
enum Example {
    Progress(stream::Job),
    Live(stream::Feed),
    Compact {
        layout: String,
        data: Value,
    },
    Pinned {
        pin: oxidt_genui::dashboard::PinnedLayout,
        data: Value,
    },
    Composition {
        layout: Node<Show>,
        data: Value,
    },
    View {
        show: Show,
        data: Value,
    },
    Block(Block),
    Decision {
        title: String,
        choices: Vec<String>,
    },
    Form(Form),
    Buttons(String),
    Survey(String),
    Vault(String),
    Connection {
        service: String,
    },
}

fn registry() -> oxidt_genui::Registry {
    let mut registry = oxidt_genui::Registry::default();
    registry
        .register("Orders", "/daily", r#"Auto("Daily orders", day, orders)"#)
        .unwrap();
    registry
}

async fn render(renderer: Renderer, input: &str) -> Result<String, String> {
    let card = match serde_json::from_str(input).map_err(|e| e.to_string())? {
        Example::Live(feed) => PreviewCard::Composition(feed.start()?.current().clone()),
        Example::Progress(job) => job.card(job.initial()?),
        Example::Pinned { pin, data } => PreviewCard::Composition(
            pin.refresh(&registry(), |key| (key == "store").then_some(&data))?,
        ),
        Example::Compact { layout, data } => {
            PreviewCard::Composition(registry().parse(&layout)?.bind(&data)?)
        }
        Example::Composition { layout, data } => PreviewCard::Composition(layout.bind(&data)?),
        Example::View { show, data } => PreviewCard::View(view(&show, &data.to_string())?),
        Example::Block(block) => PreviewCard::Block(block),
        Example::Decision { title, choices } => {
            PreviewCard::Decision(Decision::new(title, choices)?)
        }
        Example::Buttons(text) => PreviewCard::Decision(text.parse()?),
        Example::Survey(text) => PreviewCard::Form(text.parse()?),
        Example::Vault(text) => {
            PreviewCard::Vault(oxidt_genui::VaultRequest::parse(&text, "connect_github")?)
        }
        Example::Form(form) => PreviewCard::Form(form),
        Example::Connection { service } => {
            if !matches!(service.as_str(), "mail" | "calendar") {
                return Err("Choose mail or calendar".into());
            }
            PreviewCard::Connection(service)
        }
    };
    Ok(card.render(renderer).await)
}

const EXAMPLES: &str = include_str!("examples.json");

// Only this stateless preview accepts the definition alongside the answers.
#[derive(Deserialize)]
struct Preview {
    form: Value,
    pairs: Vec<(String, String)>,
}

async fn submit(
    Query(renderer): Query<Renderer>,
    Json(preview): Json<Preview>,
) -> Result<Json<Value>, (StatusCode, String)> {
    let form: Form = match preview.form {
        Value::String(text) => text.parse(),
        json => serde_json::from_value(json).map_err(|e| e.to_string()),
    }
    .map_err(|e| (StatusCode::UNPROCESSABLE_ENTITY, e))?;
    let reply = form
        .submit(&preview.pairs)
        .map_err(|error| (StatusCode::UNPROCESSABLE_ENTITY, error))?;
    let answers = serde_json::json!(reply.answers);
    let html = PreviewCard::Submission(reply).render(renderer).await;
    Ok(Json(serde_json::json!({"html":html,"answers":answers})))
}

#[tokio::main(flavor = "current_thread")]
async fn main() {
    let app = Router::new()
        .route("/stream", post(stream::stream))
        .route("/submit", post(submit))
        .route("/", get(async || Html(include_str!("index.html"))))
        .route("/guide", get(async || Html(include_str!("guide.html"))))
        .route(
            "/genui.js",
            get(async || {
                (
                    [("content-type", "text/javascript")],
                    oxidt_genui::INTERACTIONS,
                )
            }),
        )
        .route(
            "/genui.css",
            get(async || ([("content-type", "text/css")], oxidt_genui::STYLESHEET)),
        )
        .route("/prompt", get(async || registry().prompt()))
        .route("/examples.json", get(async || EXAMPLES))
        .route(
            "/gallery.js",
            get(async || {
                (
                    [("content-type", "text/javascript")],
                    include_str!("gallery.js"),
                )
            }),
        )
        .route(
            "/gallery.css",
            get(async || {
                (
                    [("content-type", "text/css")],
                    concat!(
                        include_str!(concat!(env!("OUT_DIR"), "/tailwind.css")),
                        "\n",
                        include_str!("gallery.css")
                    ),
                )
            }),
        )
        .route(
            "/preview",
            post(async |Query(renderer): Query<Renderer>, body: String| {
                render(renderer, &body)
                    .await
                    .map(Html)
                    .map_err(|e| (StatusCode::UNPROCESSABLE_ENTITY, e))
            }),
        );

    let listener = tokio::net::TcpListener::bind("127.0.0.1:3101")
        .await
        .unwrap();
    println!("Card gallery at http://{}", listener.local_addr().unwrap());
    axum::serve(listener, app).await.unwrap();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn pins_use_current_store_data_and_reject_other_sources() {
        let mut request = serde_json::json!({"pinned": {
            "pin": {"source":"store", "layout":r#"Figures("Sent", count)"#},
            "data":{"count": 321}
        }});
        for count in [321, 555] {
            request["pinned"]["data"]["count"] = count.into();
            let html = render(Renderer::default(), &request.to_string())
                .await
                .unwrap();
            assert!(html.contains(&count.to_string()));
        }
        request["pinned"]["pin"]["source"] = "other".into();
        assert!(
            render(Renderer::default(), &request.to_string())
                .await
                .is_err()
        );
    }

    #[tokio::test]
    async fn all_presets_render() {
        let examples: Value = serde_json::from_str(EXAMPLES).unwrap();
        for (name, marker) in [
            ("live", "Fulfilment"),
            ("progress", "<progress"),
            ("composition", "Weekly store report"),
            ("line", "<polyline"),
            ("bar", "width: 100.0%"),
            ("table", "<td>"),
            ("compare", "<th"),
            ("figures", "<dl"),
            ("list", "Cancelled"),
            ("decision", "type=\"submit\""),
            ("date", "type=\"date\""),
            ("multi", "type=\"checkbox\""),
            ("form", "type=\"range\""),
            ("connection", "/connections?"),
            ("buttons", "Train"),
            ("survey", "checkbox"),
            ("vault", "data-genui-vault"),
        ] {
            for dioxus in [false, true] {
                let html = render(Renderer { dioxus }, &examples[name].to_string())
                    .await
                    .unwrap();
                assert!(html.contains(marker), "{name}: {html}");
                assert!(html.contains("data-genui="), "{name}: {html}");
                if matches!(name, "table" | "line" | "bar") {
                    assert!(html.contains("data-genui-tools"));
                }
                if name == "survey" {
                    assert!(html.contains("data-genui-when=\"1:1\"") && html.contains("disabled"));
                }
            }
        }
    }

    #[tokio::test]
    async fn compact_and_json_presets_render_identically() {
        let examples: Value = serde_json::from_str(EXAMPLES).unwrap();
        let json = &examples["composition"];
        let mut compact = serde_json::json!({"compact":{
            "layout": examples["compact"], "data": json["composition"]["data"]
        }});
        for dioxus in [false, true] {
            let renderer = Renderer { dioxus };
            assert_eq!(
                render(renderer, &compact.to_string()).await.unwrap(),
                render(renderer, &json.to_string()).await.unwrap()
            );
        }
        compact["compact"]["layout"] = "Row {".into();
        let error = render(Renderer::default(), &compact.to_string())
            .await
            .unwrap_err();
        assert!(error.starts_with("Line 1, column 6:"));
    }

    #[tokio::test]
    async fn both_renderers_bind_nested_views_to_one_result() {
        let mut examples: Value = serde_json::from_str(EXAMPLES).unwrap();
        let card = &mut examples["composition"];
        let layout = &mut card["composition"]["layout"]["card"];
        layout["title"] = "<em>Store</em>".into();
        let children = layout["children"].take();
        layout["children"] = serde_json::json!([{"stack":[{"grid":children}]}]);
        card["composition"]["data"]["online"]["revenue"] = "<b>999</b>".into();
        for dioxus in [false, true] {
            let html = render(Renderer { dioxus }, &card.to_string())
                .await
                .unwrap();
            assert!(html.contains("Store") && !html.contains("<em>"));
            assert!(html.contains("999") && !html.contains("<b>"));
            assert!(html.contains("€8,260") && !html.contains("€12,480"));
            assert_eq!(html.matches("<figure").count(), 3);
            assert_eq!(html.matches("<circle").count(), 7);
            assert!(html.find("999").unwrap() < html.find("€8,260").unwrap());
            assert!(html.find("€8,260").unwrap() < html.find("Daily orders").unwrap());
        }
    }

    #[tokio::test]
    async fn preview_validates_the_form_and_returns_typed_answers_and_a_receipt() {
        let examples: Value = serde_json::from_str(EXAMPLES).unwrap();
        let form = examples["multi"]["form"].clone();
        let preview = Preview {
            form,
            pairs: vec![],
        };
        assert_eq!(
            submit(Query(Renderer::default()), Json(preview))
                .await
                .unwrap_err()
                .0,
            StatusCode::UNPROCESSABLE_ENTITY
        );
        for dioxus in [false, true] {
            let preview: Preview = serde_json::from_value(serde_json::json!({
                "form": examples["multi"]["form"],
                "pairs": [["field_0", "Weather"], ["field_0", "Tasks"]]
            }))
            .unwrap();
            let Json(reply) = submit(Query(Renderer { dioxus }), Json(preview))
                .await
                .unwrap();
            assert_eq!(
                reply["answers"][0]["value"],
                serde_json::json!(["Weather", "Tasks"])
            );
            let html = reply["html"].as_str().unwrap();
            assert!(html.contains("Weather, Tasks") && !html.contains("<input"));
        }
    }

    #[tokio::test]
    async fn edited_inputs_use_the_real_validators_and_escaping() {
        for invalid in [
            "{",
            r#"{"decision":{"title":"Pick","choices":["One","One"]}}"#,
            r#"{"connection":{"service":"calendar","url":"https://example.org"}}"#,
            r#"{"view":{"show":{"kind":"line","title":"T","columns":["x","y"]},"data":[{"x":1,"y":"abc"}]}}"#,
        ] {
            assert!(render(Renderer::default(), invalid).await.is_err());
        }
        for (dioxus, escaped) in [
            (false, "&lt;b&gt;Pick&lt;/b&gt;"),
            (true, "&#60;b&#62;Pick&#60;/b&#62;"),
        ] {
            let html = render(
                Renderer { dioxus },
                r#"{"decision":{"title":"<b>Pick</b>","choices":["A","B"]}}"#,
            )
            .await
            .unwrap();
            assert!(html.contains(escaped) && !html.contains("<b>"));
        }
    }
}
