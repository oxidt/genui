# Rendering

Show cards on the web and in SwiftUI.

## Formatting cells

Cells hold the source text, such as `1234.5` or `2026-12-01T10:00:00Z`. Pass a
formatter to show prices, dates and units the way your app does. It receives
the column heading as shown on the card and the text of the cell.

```rust
fn cell(column: &str, text: &str) -> String {
    match column {
        "Price" => format!("€{text}"),
        _ => text.to_owned(),
    }
}
assert_eq!(cell("Price", "1234.5"), "€1234.5");
```

- Topcoat: `view_card(cx, view, cell, translate)`
- Dioxus: `ViewCard { view, format_cell: |(column, text): (String, String)| cell(&column, &text) }`
- SwiftUI: `CardView(card, formatCell: { column, text in … })`

It applies to every cell, including chart readouts and a metric's target.
Charts still plot and tables still sort by the source value. The change next to
a metric and the numbers along a chart's axis stay plain numbers.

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

- `view_card(cx, view, cell, translate)` renders a view. Unrecognized or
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

## SwiftUI

In Xcode, add `https://github.com/oxidt/genui` at version
`0.10.0` and link `OxidtGenUI`. Requires Swift 6, iOS 17+ or macOS 14+.
Send resolved snapshots from the server. See `tests/fixtures/cards.json`
for the shared Rust and Swift examples.

```swift
import SwiftUI
import OxidtGenUI

let card = try JSONDecoder().decode(OxidtGenUI.Card.self, from: data)
let preview = CardView(card)
```

Tables support search and sorting. Charts support point selection.
Metric cards need `0.9.0` or later. Older releases show a table.
List actions stay read-only. For interactive decisions and forms, provide
`CardView(card, onReply: sendReply, onSubmit: submitForm)`. The app receives
the selected reply or `[(String, String)]` field pairs. Preserve repeated
names for multiple selections and validate submissions against the original
form on the server. Forms show only their title without a submit handler.
Credential entry stays in the app's trusted connection flow.

Run `swift test` on macOS to check native layout and decoding.
