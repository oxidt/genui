//! Run with synthetic data only. See BENCHMARKS.md.
use dioxus::prelude::*;
use eventsource_stream::Eventsource;
use futures_util::StreamExt;
use oxidt_genui::{
    ViewKind,
    composition::{Composition, LiveLayout, Node},
    dioxus::CompositionCard,
    view::Show,
};
use reqwest::Client;
use serde_json::{Value, json};
use std::{
    env,
    error::Error,
    time::{Duration, Instant},
};

type Result<T> = std::result::Result<T, Box<dyn Error>>;

struct Case {
    task: &'static str,
    kinds: &'static [ViewKind],
    data: Value,
    expected: &'static str,
}

fn cases() -> [Case; 3] {
    [
        Case {
            kinds: &[ViewKind::Bar],
            task: "Return just a Bar chart of city and units from /sales.",
            data: json!({"sales":[{"city":"Bonn","units":7},{"city":"Ulm","units":3}]}),
            expected: r#"Bar("Sales", city, units) from "/sales""#,
        },
        Case {
            kinds: &[ViewKind::Figures, ViewKind::Table],
            task: "Return a Row containing Figures for open, then a Table of task and owner from /tasks.",
            data: json!({"open":2,"tasks":[{"task":"Review","owner":"Sam"},{"task":"Edit","owner":"Kim"}]}),
            expected: r#"Row { Figures("Open", open) Table("Tasks", task, owner) from "/tasks" }"#,
        },
        Case {
            kinds: &[ViewKind::Compare],
            task: "Return just a Compare of plan and price from /tiers for the first and third rows.",
            data: json!({"tiers":[{"plan":"A","price":3},{"plan":"B","price":4},{"plan":"C","price":8}]}),
            expected: r#"Compare("Plans", plan, price) from "/tiers" pick [0,2]"#,
        },
    ]
}

// Titles can vary. Check the actual layout, selected rows, columns and kinds.
fn normalized(mut value: Value) -> Value {
    match &mut value {
        Value::Object(map) => {
            map.remove("title");
            for v in map.values_mut() {
                *v = normalized(v.take());
            }
        }
        Value::Array(items) => {
            for v in items {
                *v = normalized(v.take());
            }
        }
        _ => {}
    }
    value
}

fn score(case: &Case, report: Composition) -> Result<()> {
    let expected = case.expected.parse::<Node<Show>>()?.bind(&case.data)?;
    if normalized(json!(expected)) != normalized(json!(report)) {
        return Err("Check the requested layout, columns and selected rows".into());
    }
    Ok(())
}

#[derive(Default)]
struct Usage {
    input: Option<u64>,
    output: Option<u64>,
    cached: Option<u64>,
}

impl Usage {
    fn read(&mut self, event: &Value) {
        let u = event.pointer("/message/usage").unwrap_or(&event["usage"]);
        if let Some(n) = u["prompt_tokens"].as_u64() {
            self.input = Some(n);
            self.cached = u
                .pointer("/prompt_tokens_details/cached_tokens")
                .and_then(Value::as_u64);
        }
        if let Some(n) = u["input_tokens"].as_u64() {
            self.cached = u["cache_read_input_tokens"].as_u64();
            self.input = Some(
                n + self.cached.unwrap_or(0)
                    + u["cache_creation_input_tokens"].as_u64().unwrap_or(0),
            );
        }
        if let Some(n) = u["output_tokens"]
            .as_u64()
            .or(u["completion_tokens"].as_u64())
        {
            self.output = Some(n);
        }
    }
}

fn paint(composition: Composition, started: Instant, first: &mut Option<u128>) {
    if first.is_none() {
        let html = dioxus_ssr::render_element(rsx! {CompositionCard { composition }});
        if !html.is_empty() {
            *first = Some(started.elapsed().as_millis());
        }
    }
}

async fn run(provider: &str, model: &str, case: &Case, focused: bool) -> Result<Vec<Value>> {
    let client = Client::builder()
        .timeout(Duration::from_secs(90))
        .redirect(reqwest::redirect::Policy::none())
        .build()?;
    let guide = if focused {
        oxidt_genui::prompt_for(case.kinds)
    } else {
        oxidt_genui::prompt()
    };
    let mut messages = vec![
        json!({"role":"user","content":format!("{}\nData: {}\nOutput only the layout.",case.task,case.data)}),
    ];
    let mut attempts = vec![];
    for _ in 0..2 {
        let request = if provider == "claude" {
            client
                .post("https://api.anthropic.com/v1/messages")
                .header("anthropic-version", "2023-06-01")
                .header("x-api-key", env::var("ANTHROPIC_API_KEY")?)
                .json(
                    &json!({"model":model,"max_tokens":512,"stream":true,"messages":messages,
                    "system":[{"type":"text","text":guide,"cache_control":{"type":"ephemeral"}}]}),
                )
        } else {
            let (url, key) = match provider {
                "local" => ("http://127.0.0.1:18087/v1/chat/completions", None),
                "gpt" => (
                    "https://api.openai.com/v1/chat/completions",
                    Some(env::var("OPENAI_API_KEY")?),
                ),
                "gemini" => (
                    "https://generativelanguage.googleapis.com/v1beta/openai/chat/completions",
                    Some(env::var("GEMINI_API_KEY")?),
                ),
                _ => return Err("Choose gpt, claude, gemini or local".into()),
            };
            let mut all = vec![json!({"role":"system","content":guide})];
            all.extend_from_slice(&messages);
            let mut body = json!({"model":model,"messages":all,"stream":true,"stream_options":{"include_usage":true}});
            if provider == "gpt" {
                body["max_completion_tokens"] = json!(1024);
            } else {
                body["max_tokens"] = json!(512);
            }
            if provider == "local" {
                body["temperature"] = json!(0);
            }
            let mut req = client.post(url);
            if let Some(key) = key {
                req = req.bearer_auth(key);
            }
            req.json(&body)
        };
        let mut live = LiveLayout::new(case.data.clone());
        let mut answer = String::new();
        let mut usage = Usage::default();
        let mut first = None;
        let mut ended = false;
        let mut invalid = None;
        let started = Instant::now();
        let mut events = request
            .send()
            .await?
            .error_for_status()?
            .bytes_stream()
            .eventsource();
        while let Some(event) = events.next().await {
            let data = event?.data;
            if data == "[DONE]" {
                ended = true;
                break;
            }
            let event: Value = serde_json::from_str(&data)?;
            if event["type"] == "message_stop" {
                ended = true;
                break;
            }
            if !event["error"].is_null() {
                return Err("Provider stream error".into());
            }
            usage.read(&event);
            if let Some(delta) = event
                .pointer("/choices/0/delta/content")
                .or(event.pointer("/delta/text"))
                .and_then(Value::as_str)
            {
                answer.push_str(delta);
                if invalid.is_none() {
                    match live.push(delta) {
                        Ok(Some(report)) => paint(report, started, &mut first),
                        Err(error) => invalid = Some(error),
                        _ => {}
                    }
                }
            }
        }
        if !ended {
            return Err("Incomplete model response".into());
        }
        let result = match invalid {
            Some(error) => Err(error),
            None => live.finish().and_then(|report| {
                paint(report.clone(), started, &mut first);
                score(case, report).map_err(|e| e.to_string())
            }),
        };
        attempts.push(json!({"error":result.as_ref().err(),"input":usage.input,"output":usage.output,
            "cache_read":usage.cached,"first_render_ms":first,"elapsed_ms":started.elapsed().as_millis()}));
        let Err(error) = result else { break };
        messages.push(json!({"role":"assistant","content":answer}));
        messages.push(
            json!({"role":"user","content":format!("{error}. Return only the corrected layout.")}),
        );
    }
    Ok(attempts)
}

#[tokio::main(flavor = "current_thread")]
async fn main() -> Result<()> {
    let args: Vec<_> = env::args().skip(1).collect();
    let [provider, model] = args.as_slice() else {
        return Err("Expected PROVIDER MODEL".into());
    };
    let focused = env::var("GENUI_FOCUSED").as_deref() == Ok("1");
    let (mut first, mut recovered) = (0, 0);
    for case in cases() {
        let attempts = run(provider, model, &case, focused).await?;
        if attempts[0]["error"].is_null() {
            first += 1;
        } else if attempts[1]["error"].is_null() {
            recovered += 1;
        }
        println!(
            "{}",
            json!({"provider":provider,"model":model,"focused":focused,"task":case.task,"attempts":attempts})
        );
    }
    println!(
        "{}",
        json!({"first_pass":first,"recovered":recovered,"cases":cases().len()})
    );
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn score_checks_data_and_structure_beyond_parse_success() {
        for case in cases() {
            let report = case
                .expected
                .parse::<Node<Show>>()
                .unwrap()
                .bind(&case.data)
                .unwrap();
            score(&case, report).unwrap();
        }
        let case = &cases()[0];
        let wrong = case
            .expected
            .replace("Bar", "Line")
            .parse::<Node<Show>>()
            .unwrap()
            .bind(&case.data)
            .unwrap();
        assert!(score(case, wrong).is_err());
    }
    #[test]
    fn counts_cached_tokens_once() {
        let mut usage = Usage::default();
        usage.read(&json!({"message":{"usage":{"input_tokens":10,"cache_read_input_tokens":50,"cache_creation_input_tokens":5}}}));
        usage.read(&json!({"usage":{"output_tokens":12}}));
        assert_eq!(
            (usage.input, usage.output, usage.cached),
            (Some(65), Some(12), Some(50))
        );
        usage.read(&json!({"usage":{"prompt_tokens":70,"completion_tokens":9,"prompt_tokens_details":{"cached_tokens":30}}}));
        assert_eq!(
            (usage.input, usage.output, usage.cached),
            (Some(70), Some(9), Some(30))
        );
    }
}
