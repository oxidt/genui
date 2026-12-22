# Views

Turn JSON into tables, figures, charts, comparisons and metrics.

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

## Row limits

A view holds up to 50 rows and six columns. Order a list oldest first for a
`line` or a `metric`, because both keep the last 50 rows. Every other view
keeps the first 50. The card says how many rows a line, chart or table left out.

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
