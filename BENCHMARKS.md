# Compact layout benchmarks

The runner uses three fixed synthetic tasks. It asks for a bar chart, a row
of two views and a comparison of selected rows. Each task has one initial
request and at most one retry with parser, binding or scoring feedback.
The score checks layout structure and bound cells, ignoring heading text.
A syntactically valid chart of the wrong data fails.

Only [Metric in the guide](#metric-in-the-guide) measures the current guide.
The other results used shorter guides without `Metric`, so expect more input
tokens.

## Local results

One run per configuration with llama.cpp and Qwen2.5 Coder Instruct Q4_K_M.
Temperature was zero. Both models saw identical synthetic tasks. The focused
guide received the requested view kinds in advance. This is a small smoke
test. Re-run it on your target model and workload before choosing a guide.

| Model | Guide | First pass | Recovered | First input tokens | All input | All output | First render on successful tasks (ms) |
| --- | --- | --- | --- | ---: | ---: | ---: | --- |
| 0.5B | Full | 0/3 | 0/3 | 711 | 1,569 | 127 | — |
| 0.5B | Focused | 1/3 | 0/2 | 376 | 720 | 129 | 85 |
| 1.5B | Full | 3/3 | — | 711 | 711 | 55 | 239, 128, 139 |
| 1.5B | Focused | 1/3 | 0/2 | 376 | 748 | 103 | 110 |

First input includes the guide, task and data for the three initial requests.
All input and output include retries. Counts include cached tokens.
The shorter guide cut first input by 47%. With 1.5B, retries consumed
that saving. Keep the full guide for general use.

## Run locally

From the repository root, start a loopback llama.cpp server with a local
[0.5B](https://huggingface.co/Qwen/Qwen2.5-Coder-0.5B-Instruct-GGUF)
or [1.5B](https://huggingface.co/Qwen/Qwen2.5-Coder-1.5B-Instruct-GGUF) file.

```sh
llama-server -m "$GGUF" --host 127.0.0.1 --port 18087 -c 2048 -np 1 --no-webui
```

Run the following in a second terminal. The model name labels your run.
Stop the server after measuring.

```sh
cargo run --locked --manifest-path gallery/Cargo.toml --example bench -- local "$MODEL"
GENUI_FOCUSED=1 cargo run --locked --manifest-path gallery/Cargo.toml --example bench -- local "$MODEL"
```

## Hosted results

One run per model with the full guide and the same three tasks, parser and
scoring checks as above. Through Treg's DataForSEO adapter, the rules went
in the system message and both examples preceded the task in the user
message. Web search was off. Each response had a 512-token output limit.

| Model | First pass | Recovered | All input | All output | Total seconds | USD |
| --- | --- | --- | ---: | ---: | ---: | ---: |
| `gpt-4.1-mini-2025-04-14` | 1/3 | 0/2 | 1,251 | 80 | 6.24 | 0.002729 |
| `claude-sonnet-5-5` | 3/3 | — | 1,059 | 86 | 1.69 | 0.004238 |
| `gemini-4-hydrogen` | 3/3 | — | 814 | 441 | 7.13 | 0.005789 |

Totals include retries. The adapter returned completed responses, so the
times sum provider-reported task durations. First render was unmeasured.

GPT omitted the separate title on the bar chart and comparison. A second
run added “Every view starts with a quoted title. Field names follow the
title.” GPT then passed the chart and failed the row. All three scores
stayed the same. These six small trials cost $0.02707 in total and give
little reason to change the guide.

## Hosted runs

Set the provider key in the process environment and replace `$MODEL` with
a streaming model ID from that account. Each run can incur charges for up
to six requests. The runner sends only synthetic inputs and retry messages.

| Provider | Key | Command suffix after `--example bench --` |
| --- | --- | --- |
| [OpenAI](https://platform.openai.com/docs/guides/prompt-caching) | `OPENAI_API_KEY` | `gpt "$MODEL"` |
| [Anthropic](https://platform.claude.com/docs/en/build-with-claude/streaming) | `ANTHROPIC_API_KEY` | `claude "$MODEL"` |
| [Gemini](https://ai.google.dev/gemini-api/docs/openai) | `GEMINI_API_KEY` | `gemini "$MODEL"` |

Output is newline-delimited JSON. Each attempt reports elapsed time and time
from request start to first Dioxus server-rendered HTML, including previews.
Network and model startup are included. Browser paint is excluded.
Missing provider counts are null. Transport failures abort the run.
Run `cargo test --locked --manifest-path gallery/Cargo.toml --all-targets`
to check fixtures and token accounting offline.

## Compact or JSX

Models have seen far more JSX than our compact syntax. This comparison asks
whether that helps. `gallery/examples/bench/jsx.rs` reads the same layouts
written as JSX. It is part of the benchmark only and the library does not
accept it. Both guides carry the same rules and examples.

The twelve tasks include the three above and nine harder ones with nested
groups, nested fields, field names with spaces and several sources. Each
answer gets one attempt, without retry. Scoring is the same for both.

Decision rule, set before the run: with two runs per model, JSX wins only if
its total first-pass rate is at least 10 points higher and no model does worse
by more than one answer. JSX also names its attributes. After a win, test a
named title in the compact syntax before replacing the parser.

### Results

144 answers on 2026-12-20 through Treg's DataForSEO adapter, two runs per
model with provider default sampling, web search off and a 1,024-token output
limit. The rules went in the system message and the examples in an earlier
turn. Input tokens therefore differ from the hosted results above.

| Model | Compact | JSX | Output tokens, compact | Output tokens, JSX |
| --- | ---: | ---: | ---: | ---: |
| `gpt-4.1-mini-2025-04-14` | 11/24 | 16/24 | 635 | 1,005 |
| `claude-sonnet-5-5` | 23/24 | 23/24 | 941 | 1,355 |
| `gemini-4-hydrogen` | 24/24 | 24/24 | 4,158 | 4,858 |
| Total | 58/72 | 63/72 | 5,734 | 7,218 |

JSX scored 7 points higher, below the 10 points set in advance, and used 26%
more output tokens. The compact syntax stays. Claude and Gemini gained
nothing from JSX. The whole difference came from GPT-4.1 mini.

In compact, GPT left out the comma between two fields in 8 of its 13 failures,
as in `Table("Tasks", task owner)`. With only those commas added, all eight
pass, which would put compact at 66/72. In JSX it mostly added a Card nobody asked
for or put `title` or `from` on the wrong tag. All calls, including
six to test the connection, cost $0.2313.

### Clearer comma rule

The guide used to say only that children are separated with spaces. It now
also asks for commas between the title and every field. The same twelve tasks
ran twice per model again on 2026-12-20, for $0.1092.

| Model | Compact before | Compact now |
| --- | ---: | ---: |
| `gpt-4.1-mini-2025-04-14` | 11/24 | 18/24 |
| `claude-sonnet-5-5` | 23/24 | 23/24 |
| `gemini-4-hydrogen` | 24/24 | 24/24 |
| Total | 58/72 | 65/72 |

GPT still dropped a comma in two answers, and the parser now names that
mistake. The rule was written after seeing the first failures on these tasks,
so expect less gain elsewhere. The JSX guide was not revised or rerun.

### Metric in the guide

0.10.0 teaches `Metric`. The first wording made GPT worse, so the guide now
also says that every view starts with a quoted title, with an example. The
same twelve tasks ran twice per model on 2026-12-22.

| Model | 0.9.1 | First wording | 0.10.0 |
| --- | ---: | ---: | ---: |
| `gpt-4.1-mini-2025-04-14` | 18/24 | 11/24 | 15/24 |
| `claude-sonnet-5-5` | 23/24 | 24/24 | 24/24 |
| `gemini-4-hydrogen` | 24/24 | 24/24 | 24/24 |
| Total | 65/72 | 59/72 | 63/72 |

The longer rules no longer fit the adapter's system message, so the last rule
line went in an earlier turn. The 0.9.1 guide sent that way scored 16/24 with
GPT. Two shorter wordings that kept the old title rule scored 12/24 and 13/24.
The new title rule was written after seeing failures on these tasks, and
24 answers per model are few, so small differences mean little.

None of the twelve tasks needs a `Metric`. In two extra requests, one with a
target, Claude and Gemini each wrote both correctly. GPT failed both: it left
out a comma once and the braces of the `Row` once. All calls, including the
rejected wordings, cost $0.30.

### Run the comparison

The runner prints the requests and scores the answers. Any client can send
them. Write one JSON object per line with `id`, `syntax` and `answer`.
The printed system message holds the whole guide. For the results before
0.10.0 it was split at "Examples", because the adapter limits each field to 500
characters. Scoring ignores titles.

```sh
cargo run --locked --manifest-path gallery/Cargo.toml --example bench -- tasks jsx
cargo run --locked --manifest-path gallery/Cargo.toml --example bench -- tasks compact
cargo run --locked --manifest-path gallery/Cargo.toml --example bench -- score answers < answers.jsonl
```
