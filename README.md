# oxidt-genui

Build tables, figures, bar and line charts, and comparisons from a JSON result.
Apps can also supply grouped lists with badges, status and actions.

```rust
use oxidt_genui::view::{Show, view};

let request: Show = serde_json::from_str(
    r#"{"kind":"bar","title":"Orders","columns":["day","count"]}"#,
).unwrap();
let card = view(&request, r#"[{"day":"Mon","count":3}]"#).unwrap();
assert_eq!(card.rows[0], ["Mon", "3"]);
```

The host chooses the source result and enforces access. The request names
fields. Every cell comes from the source. Use `Card::decode(&message.role,
&message.card)` with BotHub client messages.

BotHub sends a resolved layout as `turn.draft_layout` during generation.
Replace the previous preview on each turn update. Clear it when absent or
when the turn ends. The final message decodes as `Card::Layout(report)`.
Only deserialize snapshots from the trusted host. Model input must go
through `Node<Show>` and data binding.

## Build a reusable view from JSON

Use `inspect` on data the current user can see. It finds objects and lists
of objects, including fields nested inside each row. `suggest` proposes a
`Show` selection. Save the reviewed selection and render it against fresh
data each time.

```rust
use oxidt_genui::{inspect, suggest, view::Show};
use serde_json::json;

let sample = json!({"summary": {"orders": 8}});
let layout = suggest(&inspect(&sample)).unwrap();
let saved = serde_json::to_string(&layout).unwrap();

let restored: Show = serde_json::from_str(&saved).unwrap();
let updated = json!({"summary": {"orders": 12, "refunds": 2}});
let view = restored.render(&updated).unwrap();
assert_eq!(view.rows[0], ["12"]);
```

For manual selection, call `group.empty("Orders")` on a group returned by
`inspect`. For a local prompt, call `builder::draft("Show the orders trend",
&[("Store", &data)])`. It matches field names and view terms such as
`trend`, `bar` and `table`. Each draft pairs a source index with a `Show`.
Check unmatched clauses before accepting the result.

The host owns source access and storage. The builder displays sample
values, so filter sensitive fields before passing data to the client.
Review proposals before sharing. Reauthorize the source on each refresh.
`Show::render` only projects selected fields and omits inferred icons
that could depend on an unselected field.

## Metrics and local dashboard edits

A `metric` selects a numeric field, optionally preceded by a date label for
a list ordered oldest first. Dioxus and Topcoat draw the last 50 readings
and compare the last two. A single reading has no delta. Percentage change
uses the magnitude of the previous reading and is omitted for a zero baseline.
An optional `Goal::AtLeast` or `Goal::AtMost` includes the boundary. The
target is visible to everyone who receives the rendered view.

```rust
use oxidt_genui::builder::Draft;
use serde_json::json;

let data = json!([{"day":"Mon","orders":8},{"day":"Tue","orders":12}]);
let sources = [("Store", &data)];
let first = Draft::default().refine("Add an orders trend", &sources).unwrap();
let next = first.refine("Make card 1 a metric at least 10", &sources).unwrap();
let board = next.refine("Rename it to Daily orders", &sources).unwrap();
let view = board.cards[0].1.render(&data).unwrap();
assert_eq!(view.metric().unwrap().percent, Some(50.0));
```

Keep source order stable during a conversation. Use card numbers, unique
fields or `it` for the last edit. Separate commands with a semicolon. Try
`add`, `make`, `rename`, `move` and `remove`. Use `replace card 2 with an orders trend` to change a source or field. Each turn returns a new
draft, so the host can retain the previous one for undo. Commands run locally.
Updating from 0.7 requires adding `goal: None` to Rust literals for `Show`
and `View`. Existing serialized selections still work.

## Time series, heatmaps and waterfalls

With the `topcoat` feature, use `topcoat::chart_card(cx, chart, cell_link)`
and serve `STYLESHEET`. Supply a typed `charts::Chart` from trusted data.

- `Lines` shares a scale across up to four series. Provide one value per
  equally spaced label, using `None` to leave a gap. Focus a column for values.
- `Heatmap` takes counts by band and column. For a populated cell the host
  callback receives `(column, band)` indices and returns a local path such
  as `Some(format!("/runs?hour={column}&band={band}"))`. Use `|_, _| None`
  for a read-only chart.
- `Dependencies` draws directed edges grouped by source. Supply metric and detail
  text for each destination. The link callback receives the original edge index
  and zero, so a grouped or cyclic map still links to the right detail view.
- `Waterfall` uses nanosecond offsets from a shared start, in display order.
  Expand any row to inspect timing, status and host-provided detail.

These charts work without JavaScript. Check `chart.valid()` before rendering
to catch inconsistent dimensions, missing samples across all series and
intervals outside the chart duration.

## Compact layouts

Open **Layout → Compact** in the gallery. Use **Data** to edit the result
shared by the Compact and JSON drafts. Each draft keeps its own layout.
The same Rust parser works with either renderer and adds no dependencies.

```text
Card("Weekly store report") {
  Row {
    Figures("Online", revenue) from "/online"
    Figures("In store", revenue) from "/store"
  }
  Line("Daily orders", day, orders) from "/daily"
}
```

Parse the model's text as one `Node<Show>`. Pass the result of the tool call
separately. Parse errors include the line and column. Binding checks fields,
chart values and row selections against the actual data.

```rust
use oxidt_genui::{composition::Node, view::Show};

let layout: Node<Show> = r#"Line("Sales", day, total) from "/days""#.parse().unwrap();
let data = serde_json::json!({"days":[{"day":"Mon","total":42}]});
let report = layout.bind(&data).unwrap();
```

### Handling invalid cards

`Registry::resolve(input, &data)` parses and binds a report in one step.
`Form::parse_checked` and `Decision::parse_checked` expose the same
`ValidationError` type. Syntax errors carry a one-based line and column.
Binding errors concern the selected data. Both carry a static diagnostic.
The existing string-returning methods still work.

### Streaming a compact layout

Pass the host's data to `LiveLayout::new` once. Feed it new text fragments
in order. Render each returned snapshot with the same composition renderer
used for static layouts.

```rust
use oxidt_genui::composition::LiveLayout;

let mut live = LiveLayout::new(serde_json::json!({
    "shop": {"sales": 42}, "deliveries": 5
}));
for delta in [
    r#"Row { Figures("Sales", sales) fr"#,
    r#"om "/shop" "#,
    r#"Figures("Sent", deliveries) }"#,
] {
    if let Some(snapshot) = live.push(delta).unwrap() {
        println!("{} views ready", snapshot.root().view_count());
    }
}
let report = live.finish().unwrap();
```

- A fragment may end inside a string, field or clause. A view waits until
  its optional `from` and `pick` clauses can no longer change its data.
  One fragment can add several views at once.
- Call `finish()` at end of input even if a preview looks complete. It checks
  the whole document, including closing braces and trailing text. Save only
  the successful final result. On error, stop and mark any preview incomplete.
- Drop the stream to cancel. Each stream buffers up to 64 KiB of UTF-8 text
  and uses the same depth and node limits as static layouts.

### Instructions for a model

Use `oxidt_genui::prompt()` as the description of your tool's `layout`
string field once the model has a result to display. It includes the rules
and two examples tested against the parser and binder. Keep the source
selection in the host.

```rust
use oxidt_genui::{composition::Node, view::Show};

let instructions = oxidt_genui::prompt();
// After the model returns the layout string, parse it and bind to the result.
let layout: Node<Show> = reply.parse()?;
let report = layout.bind(&data)?;
```

On failure, return the parser's line and column or the binding error to the
model so it can correct the layout on its next call.

Tested with Claude Sonnet 5.5 and Gemini 4 Hydrogen. Smaller models may need
retries. See the [results](BENCHMARKS.md#compact-or-jsx).

For a narrow request, `prompt_for(&[ViewKind::Bar, ViewKind::Table])`
generates examples for just those views. Order and duplicates do not affect
the guide, so the same capabilities produce a stable provider cache prefix.
Use `Decision::prompt()` or `Form::prompt()` separately for a question.
Keep the full guide as the default until you have tested your model.
[Benchmark instructions and local results](BENCHMARKS.md) cover accuracy,
time to first render and token use including retries.

## Automatic views and app components

`Auto("Daily orders", day, orders) from "/daily"` projects only the selected
columns. A numeric single row becomes figures. With distinct labels and a
numeric second column, time fields such as `day` and `date` produce a line,
other labels produce bars. Other data and truncated inputs stay tables.
Input order is preserved. Use explicit views for a specific presentation.

Register named components per host. A component expands into a read-only
Card or view, with field paths relative to its registered JSON pointer.

```rust
use oxidt_genui::Registry;
use serde_json::json;
let mut registry = Registry::default();
registry.register("Calendar", "/events", r#"Table("Agenda", day, event)"#).unwrap();
let layout = registry.parse(r#"Calendar("This week") from "/events""#).unwrap();
let report = layout.bind(&json!({"events":[{"day":"Mon","event":"School"}]})).unwrap();
assert_eq!(report.root().view_count(), 1);
```

Use `registry.prompt()` for the available names, `registry.parse(text)` for
complete layouts and `registry.stream(data)` for partial layouts. Built-in
views remain available. Bind only data authorized for the current viewer.
The normal depth, node and row limits apply after expansion.

## Interactive syntax

Parse the kind of input the host requested explicitly. For preferences,
only `reply` is valid. The button label is the entire message.

```rust
use oxidt_genui::{Decision, form::Form};
let question: Decision = r#"Card("Travel?") {
    Button("Train", reply) Button("Bus", reply)
}"#.parse().unwrap();
let form: Form = r#"Form("Trip") {
    Date("Departure") Multi("Travel", ["Bus","Train"]) Range("Days", 1, 14)
}"#.parse().unwrap();
```

Render these with the existing decision and form cards. Validate submitted
pairs with `form.submit(&pairs)` against the original server-side definition.

For a connection, supply an app-owned template and the single action the
current user may open. Never pass model output to this entry point.

```rust
use oxidt_genui::VaultRequest;
let request = VaultRequest::parse(r#"Card("Connect GitHub") {
    Text("Connect your repository") Secret("Access token")
    Button("Connect", connect_github)
}"#, "connect_github").unwrap();
```

`Secret` names the credential. The template and rendered card carry no
credential value. Bind `dioxus::VaultCard` via `on_open` or handle the
`[data-genui-vault]` button from `topcoat::vault_card` in the host.
Open the approved connection UI there. The host owns authentication,
validation and vault storage. GitHub is a playground simulation.

## Refreshing an existing layout

```rust
use oxidt_genui::live::ReactiveLayout;
use serde_json::json;
let layout = r#"Figures("Sent", sent)"#.parse().unwrap();
let mut live = ReactiveLayout::new(layout, 1, &json!({"sent":12})).unwrap();
if live.refresh(2, &json!({"sent":23})).unwrap() {
    let report = live.current(); // Pass to either composition renderer.
}
```

Feed complete snapshots of the same authorized source in increasing revision
order. A changed card returns `Ok(true)`. Duplicate, unchanged and older
updates return `Ok(false)`. Invalid data returns an error and preserves the
last good revision. Drop the instance when access ends. No model call or
layout parsing is needed during refresh.

## Pinned dashboards

Store a `PinnedLayout` per user in the host app. Run `refresh` before saving and
each time the dashboard opens. It checks the layout against the current
registry and asks the host for the data this user can read today.

```rust
use oxidt_genui::{Registry, dashboard::PinnedLayout};
use serde_json::json;

let pin = PinnedLayout {
    source: "orders".into(),
    layout: r#"Figures("Sent", sent)"#.into(),
};
let authorized_orders = json!({"sent": 23});
let report = pin.refresh(&Registry::default(), |source| {
    (source == "orders").then_some(&authorized_orders)
}).unwrap();
let saved = serde_json::to_string(&pin).unwrap();
```

The saved definition includes the opaque key and layout text, including
titles. Keep sensitive values out of the layout. Resolve keys through the
app's allowlist and return `None` when access ends. Clear the displayed card
on refresh failure.

## Composing views

Open **Layout** in the gallery to edit a weekly report. In an app, deserialize
only the layout from the model. Bind it to one result that the host has
authorized for display. Each view reads fields from that result using the
same `rows`, `columns` and optional `pick` as a standalone view.

```rust
use oxidt_genui::{composition::Node, view::Show};
use serde_json::json;

let layout: Node<Show> = serde_json::from_value(json!({
    "card": {
        "title": "Weekly report",
        "children": [
            {"view": {"kind":"figures", "title":"Store", "columns":["revenue"]}},
            {"view": {"kind":"line", "title":"Orders", "rows":"/daily",
                      "columns":["day","orders"]}}
        ]
    }
})).unwrap();
let result = json!({"revenue":"€540", "daily":[
    {"day":"Mon","orders":8}, {"day":"Tue","orders":12}
]});
let report = layout.bind(&result).unwrap();
```

Use `topcoat::composition_card(cx, report, str::to_owned, str::to_owned)`
or `rsx! { CompositionCard { composition: report } }` with the Dioxus feature.

- `card` groups children under a plain title of up to 80 characters.
- `{"row":[...]}` wraps items horizontally, `{"stack":[...]}` stacks them
  vertically and `{"grid":[...]}` keeps columns aligned across rows.
- Every group needs a child. The whole layout allows 32 nodes and six
  levels, counting the root. A missing field rejects the whole layout.
- Only data views can be leaves. Forms, decisions and connections stay
  separate and under host control.

## Portable web cards

Serve `oxidt_genui::STYLESHEET` as `text/css` and `oxidt_genui::INTERACTIONS`
as `text/javascript`. Both are embedded in the crate. The CSS uses `@scope`
to style only card subtrees and inherits Oxidt theme tokens when available.
No Tailwind build is required in browsers supporting CSS scope.

```html
<link rel="stylesheet" href="/assets/genui.css">
<script type="module">
  import { enhance } from "/assets/genui.js";
  enhance(document.querySelector("#report"));
</script>
```

Call `enhance(container)` on the parent after rendering, after hydration
and after replacing a snapshot. Only pass trusted renderer output. Each
card owns its filter, sort order, zoom and selection in memory. They survive
a fresh snapshot while the card's content stays the same, including keyboard
focus. Pass the same container each time. A card with changed content starts
over, so a chart that gains a point loses its pin. The module makes no requests.

- Tables filter the displayed rows. Click a heading to cycle through
  ascending, descending and original order. Numeric strings sort by value.
- Hover or focus a chart point to inspect it. Click, Space or Enter pins
  the value above the chart. Escape clears it. Charts with more than five points offer
  horizontal zoom up to 4×. Pin a line point to center it while zooming.
  Drag or scroll to pan, then choose **Reset zoom** to fit the chart.
- Pass translated labels as the second argument, for example
  `enhance(container, {filter: "Filtern", inspect: "Wert auswählen", zoomIn: "Vergrößern", zoomOut: "Verkleinern", resetZoom: "Zoom zurücksetzen"})`.

Static views, ordinary forms and host actions still work without this module.
Keep form submission and authorization in the host.

## Topcoat

Enable the `topcoat` feature. For the Tailwind integration, include the
Oxidt UI theme. In the app build
script, read `DEP_OXIDT_GENUI_SOURCE` and add `@source "{path}/**/*.rs";`
to the CSS passed to Tailwind. Watch that directory for changes.

- `view_card(cx, view, format_cell, translate)` renders a view. Unrecognized or
  incompatible layouts fall back to a table.
- `block_card(cx, block, format_day, translate, |_| ())` renders a read-only list.
  Only supply an action renderer for actions the app has authorized.

- `decision_card(cx, decision, reply_label)` belongs inside a native chat POST
  form. The clicked button sends its visible label as `text`. Pass
  `Some("Send a reply".into())` for the current question and `None` for
  history. Keep approvals and credentials on their dedicated routes.

- `connect_card(cx, service, chat, translate)` links to the host's Connections
  page for `mail` or `calendar`. Supply the server's missing service and
  `main` or the current chat UUID. No login or model-provided URL is accepted.

Run `cargo test` and `cargo test --all-features` to check both builds.

## Dioxus

Enable `dioxus` to use the RSX components with Dioxus 0.7. The host chooses
its platform. If using Tailwind, include the Oxidt UI theme and scan the Rust sources under
`DEP_OXIDT_GENUI_DIOXUS` in your Tailwind build.

```rust
use dioxus::prelude::*;
use oxidt_genui::{Decision, dioxus::DecisionCard};

#[component]
fn Question(decision: Decision) -> Element {
    let mut reply = use_signal(String::new);
    rsx! {
        DecisionCard { decision, on_reply: move |text| reply.set(text) }
        output { "{reply}" }
    }
}
```

Use `GenUIBuilder` for a controlled field picker with a live preview.
Pass the selection back on each edit. The host decides when to save it.

```rust
use dioxus::prelude::*;
use oxidt_genui::{dioxus::GenUIBuilder, view::Show};
use std::rc::Rc;

#[component]
fn Editor(data: Rc<serde_json::Value>, initial: Show) -> Element {
    let mut layout = use_signal(|| initial);
    rsx! {
        GenUIBuilder {
            data,
            layout: layout(),
            onchange: move |next| layout.set(next),
        }
    }
}
```

- Pass a `View` or `live.view().clone()` to `ViewCard`. Use `ProgressCard` for
  job counts, `BlockCard` for grouped lists and `ConnectCard` for a host-reported
  missing service. List actions require a host-supplied `render_action`.
- `DecisionCard` passes the visible label to `on_reply`. For a native POST,
  pass only `reply_label`. Omit both props for history.
- `FormCard` with `on_submit` validates the fields and emits a `Submission`.
  Render it with `SubmissionCard`. Give each new question its own component
  key. Without a callback, place the fields inside your own POST form.
  Always validate against the saved definition on the server before acting.

## Input cards

The host can ask for dates, multiple choices and whole numbers in one
`oxidt_genui::form::Form`. These are host-defined forms, separate from
`Card::decode`. A single field works for a standalone picker.

```json
{
  "title": "Plan a team lunch",
  "fields": [
    {"kind": "date", "label": "Lunch date"},
    {"kind": "multi", "label": "Menu options", "choices": ["Vegetarian", "Fish", "Meat"]},
    {"kind": "range", "label": "Guests", "min": 2, "max": 12}
  ]
}
```

1. Deserialize the definition into `Form`. Render `form_card(cx, form, submit_label)`
   inside the host's POST form. The gallery wraps this definition in `{"form": …}`.
2. Keep the original definition with the pending question. Check that the question
   is still open for this user, then call `form.submit(&pairs)` on that definition.
   Pass only the card controls, preserving repeated names like `field_1`.
3. Use `submission_card(cx, submission)` for the read-only result. Dates are
   `YYYY-MM-DD` strings, selections are arrays in display order, and slider values
   are integers. All visible fields are required. No free text, credentials
   or actions are accepted as input types.

### Conditional fields

For web surfaces running `enhance`, use `Form::conditional_prompt()`.
Keep `Form::prompt()` for ordinary forms. A condition names one earlier
`Multi` and an exact choice from that field.

```text
Form("Trip") {
  Multi("Travel", ["Bus", "Train"])
  Date("Train departure") when("Travel", "Train")
}
```

In JSON, add `"conditions":[{"field":1,"source":0,"choice":1}]` to the form.
Indices start at zero. Hidden inputs are disabled and their answers are
excluded. The server independently checks visibility and rejects any
submitted hidden field. The submit button stays disabled until the module
initializes conditional forms. Hosts without that capability can reject
`form.is_conditional()` before rendering.

## Live cards

Use `live::Progress::new(done, total)` for a job with a known positive total.
Pass it to `topcoat::progress_card(cx, title, detail, progress)` after each step.

For a table, bar chart or line chart, create a `live::LiveView` for the run.
Supply one to fifty source objects in order, leaving `Show.rows` and `Show.pick`
empty. Each accepted row advances the count. Invalid rows leave the previous
snapshot intact. The host chooses how to deliver each update.

```rust
use oxidt_genui::{live::LiveView, view::Show};
use serde_json::json;

let show: Show = serde_json::from_value(json!({
    "kind": "line", "title": "Orders", "columns": ["day", "count"]
})).unwrap();
let mut chart = LiveView::new(show, 2).unwrap();
chart.push(&json!({"day": "Mon", "count": 12})).unwrap();
assert_eq!(chart.progress().percent(), 50);
chart.push(&json!({"day": "Tue", "count": 18})).unwrap();
assert!(chart.progress().complete());
assert_eq!(chart.view().rows.len(), 2);
```

## Upgrading from 0.1

The new `Card::Layout` variant requires a match arm in exhaustive matches.
Render a validated snapshot with `composition_card` or `CompositionCard`.

## Installation

Add the public Git tag under `[dependencies]`.
Omit `features` if you only need the data types and validation.

```toml
oxidt-genui = { git = "https://github.com/oxidt/genui", tag = "v0.8.0", features = ["topcoat"] }
```

The Topcoat and Dioxus renderers use [Oxidt Icons](https://github.com/oxidt/oxidt-icons) for weather and location symbols.

## SwiftUI

In Xcode, add `https://github.com/oxidt/genui` at version
`0.5.0` and link `OxidtGenUI`. Requires Swift 6, iOS 17+ or macOS 14+.
Send resolved snapshots from the server. See `tests/fixtures/cards.json`
for the shared Rust and Swift examples.

```swift
import SwiftUI
import OxidtGenUI

let card = try JSONDecoder().decode(OxidtGenUI.Card.self, from: data)
let preview = CardView(card)
```

Tables support search and sorting. Charts support point selection.
Metric cards need a release after `0.8.0`. Older ones show a table.
List actions stay read-only. For interactive decisions and forms, provide
`CardView(card, onReply: sendReply, onSubmit: submitForm)`. The app receives
the selected reply or `[(String, String)]` field pairs. Preserve repeated
names for multiple selections and validate submissions against the original
form on the server. Forms show only their title without a submit handler.
Credential entry stays in the app's trusted connection flow.

Run `swift test` on macOS to check native layout and decoding.

## Interactive gallery

From the repository root, run `cargo run --locked --manifest-path gallery/Cargo.toml`
and open [the gallery](http://127.0.0.1:3101). The gallery has its own Cargo
workspace so applications only pull in the library.

Open the [component guide](http://127.0.0.1:3101/guide) for examples.
Try **Buttons**, **Survey** or **Vault** to edit compact interactions.
Choose **Live data → Play data** to refresh a card from four snapshots.

Edit the input to render a card locally. For charts, figures, tables and
comparisons, `view.show` selects fields from `view.data`. Switch examples
to compare drafts or reset the selected one. Reloading clears draft edits.

Choose **Layout → Compact → Pin layout** to save up to six definitions in
this browser. Edit **Data** and select **Refresh from Data** to update the
dashboard. Reloading keeps pins and restores the sample data. **Unpin**
removes the saved definition.

Use the **Topcoat** and **Dioxus** buttons to compare server-rendered HTML
from the same draft. Switching renderers cancels the current stream and
resets the preview. The gallery handles interactions with its existing
JavaScript and Rust endpoints.

Choose **Layout → Compact → Stream** to replay the layout one view at a time.
The replay knows the total in advance. A live model stream needs no total.

Choose **Progress → Start** or **Stream** on a table, bar chart or line chart.
The local server replays the editor data over one newline-delimited JSON
response. **Stop** keeps the last snapshot. **Replay** starts a fresh run.
Editing the input or switching examples cancels the previous run.

Decision replies and connection links are simulations. The gallery sends
nothing to chat, opens no account forms and stores no credentials.

Run `cargo test --locked --manifest-path gallery/Cargo.toml` to check the examples.
With the gallery running, test both renderers using only the embedded
stylesheet in an isolated browser subtree.

```sh
agent-browser --session genui-test open http://127.0.0.1:3101/
agent-browser --session genui-test eval --stdin < gallery/tests/cards.js
agent-browser --session genui-test close
```

Run `bun gallery/tests/visual.js` with the gallery open locally and
`agent-browser` installed. It exercises keyboard navigation and compares both
renderers at 360 and 640 pixels in isolated CSS scopes. Baselines use Chrome
on macOS with Arial. Review any differences before updating with `--update`.
