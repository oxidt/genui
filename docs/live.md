# Live data

Stream results, refresh cards and pin dashboards.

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

## BotHub messages

Use `Card::decode(&message.role, &message.card)` with BotHub client messages.
BotHub sends a resolved layout as `turn.draft_layout` during generation.
Replace the previous preview on each turn update. Clear it when absent or
when the turn ends. The final message decodes as `Card::Layout(report)`.
Only deserialize snapshots from the trusted host. Model input must go
through `Node<Show>` and data binding.
