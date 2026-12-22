# Layouts

Compose several views, written by an app or a model.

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
  Metric("Orders today", day, orders) from "/daily" at_least 100
}
```

`Metric` takes a number, optionally with a time label before it. End it with
`at_least` or `at_most` and a number to show a target.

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
`ValidationError` type. Return its text to the model so it can correct the
layout on its next call.

```rust
use oxidt_genui::Registry;
use serde_json::json;

let data = json!({"days": [{"day": "Mon", "total": 42}]});
let error = Registry::default()
    .resolve(r#"Line("Sales", day, totl) from "/days""#, &data)
    .unwrap_err();
assert_eq!(
    error.to_string(),
    "A column names a field the rows do not have: totl. Available: day, total"
);
```

- A syntax error carries a one-based line and column.
- A binding error carries the field or pointer at fault as `name`, and up to
  24 that would work as `available`. It never holds a value from the data.
- Object keys count as field names. If your keys are sensitive, such as email
  addresses, show and log only `message`.

`Node::bind` returns only the constant message. `LiveLayout` returns the full text.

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
use oxidt_genui::Registry;

let instructions = oxidt_genui::prompt();
// After the model returns the layout string, parse it and bind to the result.
let report = Registry::default().resolve(&reply, &data)?;
```

Tested with Claude Sonnet 5.5 and Gemini 4 Hydrogen, before the guide
included `Metric`. Smaller models may need retries. See the [results](../BENCHMARKS.md#compact-or-jsx).

For a narrow request, `prompt_for(&[ViewKind::Bar, ViewKind::Table])`
generates examples for just those views. Order and duplicates do not affect
the guide, so the same capabilities produce a stable provider cache prefix.
Use `Decision::prompt()` or `Form::prompt()` separately for a question.
Keep the full guide as the default until you have tested your model.
[Benchmark instructions and local results](../BENCHMARKS.md) cover accuracy,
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

Use `topcoat::composition_card(cx, report, |_, text| text.into(), str::to_owned)`
or `rsx! { CompositionCard { composition: report } }` with the Dioxus feature.

- `card` groups children under a plain title of up to 80 characters.
- `{"row":[...]}` wraps items horizontally, `{"stack":[...]}` stacks them
  vertically and `{"grid":[...]}` keeps columns aligned across rows.
- Every group needs a child. The whole layout allows 32 nodes and six
  levels, counting the root. A missing field rejects the whole layout.
- Only data views can be leaves. Forms, decisions and connections stay
  separate and under host control.
