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

#[path = "bench/jsx.rs"]
mod jsx;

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

/// Harder layouts for comparing notations. The first three cases stay as they
/// were, so earlier results in BENCHMARKS.md remain comparable.
fn syntax_cases() -> Vec<Case> {
    let mut all = Vec::from(cases());
    for (task, data, expected) in [
        (
            "Show signups per week as a Line chart.",
            json!({"growth":{"weekly":[{"week":"W1","signups":14},{"week":"W2","signups":19},{"week":"W3","signups":17}]}}),
            r#"Line("Signups", week, signups) from "/growth/weekly""#,
        ),
        (
            "Show the net total and the tax of the order amount as Figures. Select the fields from the root of the data.",
            json!({"id":"A-9","amount":{"net":"84.00","tax":"15.96"}}),
            r#"Figures("Order", amount/net, amount/tax)"#,
        ),
        (
            "List every product with its item name and stock level in a Table.",
            json!({"products":[{"item name":"Lamp","stock level":4},{"item name":"Desk","stock level":1}]}),
            r#"Table("Stock", "item name", "stock level") from "/products""#,
        ),
        (
            "Make a Card titled Store. Put a Row with Figures for revenue and Figures for returns inside it, then a Line of orders by day below that Row.",
            json!({"revenue":540,"returns":3,"daily":[{"day":"Mon","orders":8},{"day":"Tue","orders":12}]}),
            r#"Card("Store") { Row { Figures("Revenue", revenue) Figures("Returns", returns) } Line("Orders", day, orders) from "/daily" }"#,
        ),
        (
            "Make a Grid of three Figures: open from /tickets, unread from /mail and due from /invoices, in that order.",
            json!({"tickets":{"open":6},"mail":{"unread":21},"invoices":{"due":2}}),
            r#"Grid { Figures("Tickets", open) from "/tickets" Figures("Mail", unread) from "/mail" Figures("Invoices", due) from "/invoices" }"#,
        ),
        (
            "Show a Table of the invoices with number, customer, total and status, in that order.",
            json!({"report":{"month":"May","invoices":[{"number":"R1","customer":"Ada","total":40,"status":"paid","internal":1},{"number":"R2","customer":"Bo","total":75,"status":"open","internal":2}]}}),
            r#"Table("Invoices", number, customer, total, status) from "/report/invoices""#,
        ),
        (
            "Make a Stack. First a Compare of name, memory and price for the second and fourth server. Below it a Table of region and latency.",
            json!({"servers":[{"name":"S","memory":"2 GB","price":4},{"name":"M","memory":"4 GB","price":8},{"name":"L","memory":"8 GB","price":15},{"name":"XL","memory":"16 GB","price":29}],"regions":[{"region":"Bonn","latency":12},{"region":"Oslo","latency":31}]}),
            r#"Stack { Compare("Servers", name, memory, price) from "/servers" pick [1,3] Table("Regions", region, latency) from "/regions" }"#,
        ),
        (
            "Use an Auto view for the temperature by hour.",
            json!({"forecast":[{"hour":"09:00","temperature":11},{"hour":"10:00","temperature":13}]}),
            r#"Auto("Temperature", hour, temperature) from "/forecast""#,
        ),
        (
            "Make a Card titled Traffic holding a Stack. In the Stack put a Grid with a Bar of visits by page and a Bar of visits by country, then a Line of visits by day after the Grid.",
            json!({"pages":[{"page":"/","visits":90},{"page":"/docs","visits":41}],"countries":[{"country":"DE","visits":77},{"country":"AT","visits":30}],"days":[{"day":"Mon","visits":60},{"day":"Tue","visits":71}]}),
            r#"Card("Traffic") { Stack { Grid { Bar("Pages", page, visits) from "/pages" Bar("Countries", country, visits) from "/countries" } Line("Days", day, visits) from "/days" } }"#,
        ),
    ] {
        all.push(Case {
            kinds: &[],
            task,
            data,
            expected,
        });
    }
    all
}

fn question(case: &Case) -> String {
    format!(
        "{}\nData: {}\nOutput only the layout.",
        case.task, case.data
    )
}

fn guide(syntax: &str) -> Result<String> {
    match syntax {
        "compact" => Ok(oxidt_genui::prompt()),
        "jsx" => Ok(jsx::prompt()),
        _ => Err("Choose compact or jsx".into()),
    }
}

/// Score one finished answer. Both notations bind and compare the same way.
fn check(case: &Case, syntax: &str, answer: &str) -> Result<()> {
    let layout = match syntax {
        "compact" => answer.parse::<Node<Show>>()?,
        "jsx" => jsx::parse(answer)?,
        _ => return Err("Choose compact or jsx".into()),
    };
    // Binding turns Auto into the view it picked, so compare that choice first.
    let autos = |node: &Node<Show>| json!(node).to_string().matches(r#""kind":"auto""#).count();
    if autos(&layout) != autos(&case.expected.parse()?) {
        return Err("Use Auto only where the task asks for it".into());
    }
    score(case, layout.bind(&case.data)?)
}

/// Print one request per line for any client to run.
fn print_tasks(syntax: &str) -> Result<()> {
    let system = guide(syntax)?;
    for (id, case) in syntax_cases().iter().enumerate() {
        println!(
            "{}",
            json!({"id":id,"syntax":syntax,"system":system,"user":question(case)})
        );
    }
    Ok(())
}

/// Add an error to each `{id, syntax, answer}` line. Null means it passed.
fn score_answers() -> Result<()> {
    let all = syntax_cases();
    for line in std::io::stdin().lines() {
        let mut row: Value = serde_json::from_str(&line?)?;
        let case = row["id"].as_u64().and_then(|id| all.get(id as usize));
        let (Some(case), Some(syntax), Some(answer)) =
            (case, row["syntax"].as_str(), row["answer"].as_str())
        else {
            return Err("Expected id, syntax and answer on every line".into());
        };
        row["error"] = json!(check(case, syntax, answer).err().map(|e| e.to_string()));
        println!("{row}");
    }
    Ok(())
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
    let mut messages = vec![json!({"role":"user","content":question(case)})];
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
        return Err("Expected PROVIDER MODEL, tasks SYNTAX or score answers".into());
    };
    match (provider.as_str(), model.as_str()) {
        ("tasks", syntax) => return print_tasks(syntax),
        ("score", "answers") => return score_answers(),
        _ => {}
    }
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
    fn both_notations_accept_the_same_answers() {
        for case in syntax_cases() {
            check(&case, "compact", case.expected).unwrap();
            let layout = case.expected.parse::<Node<Show>>().unwrap();
            let text = jsx::write(&layout);
            assert_eq!(jsx::parse(&text), Ok(layout));
            check(&case, "jsx", &text).unwrap();
        }
        for example in jsx::prompt().lines().filter(|l| l.starts_with('<')) {
            jsx::parse(example).unwrap();
        }
        let case = &cases()[0];
        for wrong in [
            "",
            "<Bar",
            "<Bar title=\"Sales\" />",
            "<Bar fields={[\"city\",\"units\"]} from=\"/sales\" />",
            "<Row></Card>",
            "```<Row></Row>```",
            "<Row from=\"/sales\"><Bar title=\"Sales\" fields={[\"city\",\"units\"]} from=\"/sales\" /></Row>",
        ] {
            assert!(check(case, "jsx", wrong).is_err(), "{wrong}");
        }
        assert!(
            jsx::parse("<Row title=\"A\"><Auto title=\"A\" fields={[\"a\"]} /></Row>").is_err()
        );
        let all = syntax_cases();
        let auto = all.iter().find(|c| c.expected.starts_with("Auto")).unwrap();
        let line = auto.expected.replace("Auto", "Line");
        assert!(check(auto, "compact", &line).is_err());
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
