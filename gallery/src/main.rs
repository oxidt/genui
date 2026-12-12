mod stream;

use axum::{
    Json, Router,
    http::StatusCode,
    response::Html,
    routing::{get, post},
};
use oxidt_genui::{
    Decision,
    blocks::Block,
    form::Form,
    topcoat::{block_card, connect_card, decision_card, form_card, submission_card, view_card},
    view::{Show, view},
};
use oxidt_ui as _;
use serde::Deserialize;
use serde_json::Value;
use topcoat::{context::Cx, view::ViewExt};

// Only the gallery understands this envelope. Views start with a request and
// source data, and a connection is always a separate host-side preview.
#[derive(Deserialize)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
enum Example {
    Progress(stream::Job),
    View { show: Show, data: Value },
    Block(Block),
    Decision { title: String, choices: Vec<String> },
    Form(Form),
    Connection { service: String },
}

async fn render(input: &str) -> Result<String, String> {
    let cx = Cx::new();
    let card = match serde_json::from_str(input).map_err(|e| e.to_string())? {
        Example::Progress(job) => job.card(&cx, job.initial()?),
        Example::View { show, data } => {
            let shown = view(&show, &data.to_string())?;
            view_card(&cx, shown, str::to_owned, str::to_owned)
        }
        Example::Block(block) => block_card(&cx, block, str::to_owned, str::to_owned, |_| ()),
        Example::Decision { title, choices } => decision_card(
            &cx,
            Decision::new(title, choices)?,
            Some("Choose a reply".into()),
        ),
        Example::Form(form) => form_card(&cx, form, "Submit".into()),
        Example::Connection { service } => {
            if !matches!(service.as_str(), "mail" | "calendar") {
                return Err("Choose mail or calendar".into());
            }
            connect_card(&cx, &service, "main", str::to_owned)
        }
    };
    Ok(card.single().await.unwrap().render(&cx))
}

const EXAMPLES: &str = include_str!("examples.json");

// Only this stateless preview accepts the definition alongside the answers.
#[derive(Deserialize)]
struct Preview {
    form: Form,
    pairs: Vec<(String, String)>,
}

async fn submit(Json(preview): Json<Preview>) -> Result<Json<Value>, (StatusCode, String)> {
    let reply = preview
        .form
        .submit(&preview.pairs)
        .map_err(|error| (StatusCode::UNPROCESSABLE_ENTITY, error))?;
    let cx = Cx::new();
    let answers = serde_json::json!(reply.answers);
    let html = submission_card(&cx, reply)
        .single()
        .await
        .unwrap()
        .render(&cx);
    Ok(Json(serde_json::json!({"html":html,"answers":answers})))
}

#[tokio::main(flavor = "current_thread")]
async fn main() {
    let app = Router::new()
        .route("/stream", post(stream::stream))
        .route("/submit", post(submit))
        .route("/", get(async || Html(include_str!("index.html"))))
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
            post(async |body: String| {
                render(&body)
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
    async fn all_presets_render() {
        let examples: Value = serde_json::from_str(EXAMPLES).unwrap();
        for (name, marker) in [
            ("progress", "<progress"),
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
        ] {
            let html = render(&examples[name].to_string()).await.unwrap();
            assert!(html.contains(marker), "{name}");
        }
    }

    #[tokio::test]
    async fn preview_validates_the_form_and_returns_typed_answers_and_a_receipt() {
        let examples: Value = serde_json::from_str(EXAMPLES).unwrap();
        let form: Form = serde_json::from_value(examples["multi"]["form"].clone()).unwrap();
        let preview = Preview {
            form,
            pairs: vec![],
        };
        assert_eq!(
            submit(Json(preview)).await.unwrap_err().0,
            StatusCode::UNPROCESSABLE_ENTITY
        );
        let preview: Preview = serde_json::from_value(serde_json::json!({
            "form": examples["multi"]["form"],
            "pairs": [["field_0", "Weather"], ["field_0", "Tasks"]]
        }))
        .unwrap();
        let Json(reply) = submit(Json(preview)).await.unwrap();
        assert_eq!(
            reply["answers"][0]["value"],
            serde_json::json!(["Weather", "Tasks"])
        );
        let html = reply["html"].as_str().unwrap();
        assert!(html.contains("Weather, Tasks") && !html.contains("<input"));
    }

    #[tokio::test]
    async fn edited_inputs_use_the_real_validators_and_escaping() {
        for invalid in [
            "{",
            r#"{"decision":{"title":"Pick","choices":["One","One"]}}"#,
            r#"{"connection":{"service":"calendar","url":"https://example.org"}}"#,
            r#"{"view":{"show":{"kind":"line","title":"T","columns":["x","y"]},"data":[{"x":1,"y":"abc"}]}}"#,
        ] {
            assert!(render(invalid).await.is_err());
        }
        let html = render(r#"{"decision":{"title":"<b>Pick</b>","choices":["A","B"]}}"#)
            .await
            .unwrap();
        assert!(html.contains("&lt;b&gt;Pick&lt;/b&gt;"));
    }
}
