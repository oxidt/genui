# Compact layout benchmarks

The runner uses three fixed synthetic tasks. It asks for a bar chart, a row
of two views and a comparison of selected rows. Each task has one initial
request and at most one retry with parser, binding or scoring feedback.
The score checks layout structure and bound cells, ignoring heading text.
A syntactically valid chart of the wrong data fails.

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
