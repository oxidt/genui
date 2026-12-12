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

## Topcoat

Enable the `topcoat` feature and include the Oxidt UI theme. In the app build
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
   are integers. All fields are required. No free text, credentials or actions
   are accepted as input types.

For a live slider readout, the gallery updates the hidden `output` in the
same `[data-genui-field]` on input. Native controls submit without JavaScript.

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

## Installation

With your Oxidt registry configured in Cargo, add this under `[dependencies]`.
Omit `features` if you only need the data types and validation.

```toml
oxidt-genui = { version = "0.1.0", registry = "oxidt", features = ["topcoat"] }
```

## Interactive gallery

From the repository root, run `cargo run --locked --manifest-path gallery/Cargo.toml`
and open [the gallery](http://127.0.0.1:3101). The gallery has its own Cargo
workspace so applications only pull in the library.

Edit the JSON to render a card locally. For charts, figures, tables and
comparisons, `view.show` selects fields from `view.data`. Switch examples
to compare drafts or reset the selected one. Reloading clears all edits.

Choose **Progress → Start** or **Stream** on a table, bar chart or line chart.
The local server replays the editor data over one newline-delimited JSON
response. **Stop** keeps the last snapshot. **Replay** starts a fresh run.
Editing the input or switching examples cancels the previous run.

Decision replies and connection links are simulations. The gallery sends
nothing to chat, opens no account forms and stores no credentials.

Run `cargo test --locked --manifest-path gallery/Cargo.toml` to check the examples.
