use axum::{
    Router,
    http::StatusCode,
    response::Html,
    routing::{get, post},
};
use oxidt_genui::{
    Decision,
    blocks::Block,
    topcoat::{block_card, connect_card, decision_card, view_card},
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
    View { show: Show, data: Value },
    Block(Block),
    Decision { title: String, choices: Vec<String> },
    Connection { service: String },
}

async fn render(input: &str) -> Result<String, String> {
    let cx = Cx::new();
    let card = match serde_json::from_str(input).map_err(|e| e.to_string())? {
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

#[tokio::main(flavor = "current_thread")]
async fn main() {
    let app = Router::new()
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
            ("line", "<polyline"),
            ("bar", "width: 100.0%"),
            ("table", "<td>"),
            ("compare", "<th"),
            ("figures", "<dl"),
            ("list", "Cancelled"),
            ("decision", "type=\"submit\""),
            ("connection", "/connections?"),
        ] {
            let html = render(&examples[name].to_string()).await.unwrap();
            assert!(html.contains(marker), "{name}");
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
            assert!(render(invalid).await.is_err());
        }
        let html = render(r#"{"decision":{"title":"<b>Pick</b>","choices":["A","B"]}}"#)
            .await
            .unwrap();
        assert!(html.contains("&lt;b&gt;Pick&lt;/b&gt;"));
    }
}
