//! Replay the editor's sample data one result at a time. Dropping the
//! response drops the timer and the remaining rows along with it.
use super::{Example, PreviewCard, Renderer};
use axum::extract::Query;
use axum::{body::Body, http::StatusCode, response::IntoResponse};
use futures_util::stream;
use oxidt_genui::{
    composition::LiveLayout,
    live::{LiveView, Progress, ReactiveLayout},
    view::MAX_ROWS,
};
use serde::Deserialize;
use serde_json::{Value, json};
use std::{convert::Infallible, time::Duration};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Job {
    title: String,
    steps: Vec<String>,
}

impl Job {
    pub fn initial(&self) -> Result<Progress, &'static str> {
        if self.title.trim().is_empty()
            || self.title.chars().count() > 80
            || !(1..=MAX_ROWS).contains(&self.steps.len())
            || self
                .steps
                .iter()
                .any(|s| s.trim().is_empty() || s.chars().count() > 160)
        {
            return Err("Supply a short title and one to fifty short step descriptions");
        }
        Progress::new(0, self.steps.len())
    }

    pub fn card(&self, progress: Progress) -> PreviewCard {
        let detail = match progress.done() {
            0 => "Ready to start".to_string(),
            n => self.steps[n - 1].clone(),
        };
        PreviewCard::Progress(self.title.clone(), detail, progress)
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Feed {
    layout: String,
    snapshots: Vec<Value>,
}

impl Feed {
    pub fn start(&self) -> Result<ReactiveLayout, String> {
        if !(1..=MAX_ROWS).contains(&self.snapshots.len()) {
            return Err("Supply one to fifty data snapshots".into());
        }
        Ok(ReactiveLayout::new(
            self.layout.parse()?,
            0,
            &self.snapshots[0],
        )?)
    }
}

enum Run {
    Live(Box<ReactiveLayout>, Vec<Value>),
    Job(Job),
    Compact {
        live: Option<LiveLayout>,
        layout: String,
        offset: usize,
        total: usize,
    },
    Rows(Box<LiveView>, Vec<Value>),
}

impl Run {
    fn new(example: Example) -> Result<Self, String> {
        match example {
            Example::Live(feed) => Ok(Self::Live(Box::new(feed.start()?), feed.snapshots)),
            Example::Compact { layout, data } => {
                // Only the replay knows the total in advance. Feed the text
                // incrementally, just as a host would feed model deltas.
                let registry = super::registry();
                let total = registry.parse(&layout)?.view_count();
                Ok(Self::Compact {
                    live: Some(registry.stream(data)),
                    layout,
                    offset: 0,
                    total,
                })
            }
            Example::Progress(job) => {
                job.initial()?;
                Ok(Self::Job(job))
            }
            Example::View { mut show, mut data } => {
                let Some(Value::Array(rows)) = data.pointer_mut(&show.rows) else {
                    return Err("Streaming needs an array of rows".into());
                };
                show.rows.clear();
                Ok(Self::Rows(
                    Box::new(LiveView::new(show, rows.len())?),
                    std::mem::take(rows),
                ))
            }
            _ => Err("Choose a compact layout, progress, table, bar or line".into()),
        }
    }

    async fn frame(
        &mut self,
        renderer: Renderer,
        index: usize,
    ) -> Result<(Progress, String), String> {
        let (progress, card) = match self {
            Self::Compact {
                live,
                layout,
                offset,
                total,
            } => {
                let progress = Progress::new(index + 1, *total)?;
                let snapshot = if progress.complete() {
                    let mut stream = live.take().unwrap();
                    stream.push(&layout[*offset..])?;
                    stream.finish()?
                } else {
                    let stream = live.as_mut().unwrap();
                    loop {
                        let rest = &layout[*offset..];
                        let ch = rest.chars().next().ok_or("Stream ended early")?;
                        *offset += ch.len_utf8();
                        if let Some(snapshot) = stream.push(&rest[..ch.len_utf8()])? {
                            break snapshot;
                        }
                    }
                };
                (progress, PreviewCard::Composition(snapshot))
            }
            Self::Live(layout, snapshots) => {
                layout.refresh(index as u64, &snapshots[index])?;
                (
                    Progress::new(index + 1, snapshots.len())?,
                    PreviewCard::Composition(layout.current().clone()),
                )
            }
            Self::Job(job) => {
                let progress = Progress::new(index + 1, job.steps.len())?;
                (progress, job.card(progress))
            }
            Self::Rows(view, rows) => {
                view.push(&rows[index])?;
                (view.progress(), PreviewCard::View(view.view().clone()))
            }
        };
        let html = card.render(renderer).await;
        Ok((progress, html))
    }
}

pub async fn stream(
    Query(renderer): Query<Renderer>,
    body: String,
) -> Result<impl IntoResponse, (StatusCode, String)> {
    let run = serde_json::from_str(&body)
        .map_err(|e| e.to_string())
        .and_then(Run::new)
        .map_err(|error| (StatusCode::UNPROCESSABLE_ENTITY, error))?;

    let frames = stream::unfold(Some((run, 0)), move |state| async move {
        let (mut run, index) = state?;
        if index > 0 {
            tokio::time::sleep(Duration::from_millis(900)).await;
        }
        let (message, next) = match run.frame(renderer, index).await {
            Ok((progress, html)) => (
                json!({"html": html, "progress": progress}),
                (!progress.complete()).then_some((run, index + 1)),
            ),
            Err(error) => (json!({"error": error}), None),
        };
        Some((Ok::<_, Infallible>(format!("{message}\n")), next))
    });
    Ok((
        [("content-type", "application/x-ndjson")],
        Body::from_stream(frames),
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn live_layout_refreshes_existing_views_in_both_renderers() {
        let examples: Value = serde_json::from_str(crate::EXAMPLES).unwrap();
        for dioxus in [false, true] {
            let mut run =
                Run::new(serde_json::from_value(examples["live"].clone()).unwrap()).unwrap();
            for (i, sent) in [12, 23, 37, 49].into_iter().enumerate() {
                let (_, html) = run.frame(Renderer { dioxus }, i).await.unwrap();
                assert!(
                    html.contains(&format!(">{sent}<")) && html.contains("By hub"),
                    "{html}"
                );
            }
        }
    }

    #[tokio::test]
    async fn streamed_rows_arrive_in_order_and_finish_with_the_static_card() {
        let body = json!({"view":{
            "show":{"title":"Results", "kind":"table", "columns":["name"], "rows":"/hits"},
            "data":{"hits":[{"name":"First"},{"name":"Second"}]}
        }})
        .to_string();
        for dioxus in [false, true] {
            let renderer = Renderer { dioxus };
            let response = stream(Query(renderer), body.clone())
                .await
                .unwrap()
                .into_response();
            assert_eq!(response.headers()["content-type"], "application/x-ndjson");
            let bytes = axum::body::to_bytes(response.into_body(), 32_768)
                .await
                .unwrap();
            let frames: Vec<Value> = std::str::from_utf8(&bytes)
                .unwrap()
                .lines()
                .map(|line| serde_json::from_str(line).unwrap())
                .collect();
            assert_eq!(frames.len(), 2);
            assert_eq!(frames[0]["progress"], json!({"done":1, "total":2}));
            let first = frames[0]["html"].as_str().unwrap();
            assert!(first.contains("First") && !first.contains("Second"));
            assert_eq!(frames[1]["progress"], json!({"done":2, "total":2}));
            assert_eq!(
                frames[1]["html"],
                crate::render(renderer, &body).await.unwrap()
            );
        }
    }

    #[tokio::test]
    async fn compact_replay_adds_one_view_per_frame_and_finishes_like_preview() {
        let examples: Value = serde_json::from_str(crate::EXAMPLES).unwrap();
        let body = json!({"compact":{
            "layout":examples["compact"], "data":examples["composition"]["composition"]["data"]
        }})
        .to_string();
        for dioxus in [false, true] {
            let renderer = Renderer { dioxus };
            let mut run = Run::new(serde_json::from_str(&body).unwrap()).unwrap();
            for index in 0..3 {
                let (progress, html) = run.frame(renderer, index).await.unwrap();
                assert_eq!(progress, Progress::new(index + 1, 3).unwrap());
                assert_eq!(html.matches("<figure").count(), index + 1);
                assert!(html.contains("€12,480"));
                assert_eq!(html.contains("€8,260"), index >= 1);
                assert_eq!(html.contains("<polyline"), index == 2);
                if progress.complete() {
                    assert_eq!(html, crate::render(renderer, &body).await.unwrap());
                }
            }
        }
    }

    #[tokio::test]
    async fn invalid_jobs_and_non_streaming_examples_are_rejected() {
        for body in [
            json!({"progress":{"title":"Job", "steps":[]}}),
            json!({"progress":{"title":"Job", "steps":[" "]}}),
            json!({"connection":{"service":"mail"}}),
        ] {
            assert!(
                stream(Query(Renderer::default()), body.to_string())
                    .await
                    .is_err()
            );
        }
    }
}
