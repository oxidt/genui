# oxidt-genui

Show JSON as tables, figures, charts, metrics and comparisons, in Topcoat,
Dioxus or SwiftUI. An app or a language model picks the view and names the
fields. Every value in a cell comes from your data, so a model cannot make one
up. It only writes titles and targets.

```rust
use oxidt_genui::Registry;
use serde_json::json;

let data = json!({"days": [{"day": "Mon", "total": 42}, {"day": "Tue", "total": 57}]});
// Text from a model, or from your own code.
let layout = r#"Card("Sales") {
    Metric("Today", day, total) from "/days" at_least 50
    Line("This week", day, total) from "/days"
}"#;
let report = Registry::default().resolve(layout, &data).unwrap();
assert_eq!(report.root().view_count(), 2);
```

If a layout does not fit the data, the error names the field at fault and the
fields available. Send it back to the model for another try.

## Install

```toml
oxidt-genui = { git = "https://github.com/oxidt/genui", tag = "v0.10.0", features = ["topcoat"] }
```

Use the feature `topcoat` or `dioxus` for a web renderer. Without a feature you
get the data types and validation. The renderers use
[Oxidt Icons](https://github.com/oxidt/oxidt-icons) for weather and location symbols.

For SwiftUI, add `https://github.com/oxidt/genui` at version `0.10.0` in Xcode
and link `OxidtGenUI`. It requires Swift 6 and iOS 17 or macOS 14.

## Render

```rust
// Topcoat
composition_card(cx, report, |_column, text| text.into(), str::to_owned)

// Dioxus
rsx! { CompositionCard { composition: report } }
```

```swift
// SwiftUI, from the report your server sent as JSON
CardView(try JSONDecoder().decode(OxidtGenUI.Card.self, from: data))
```

On the web, also serve the embedded `STYLESHEET`. Add `INTERACTIONS` for
filtering, sorting and zooming. See [Rendering](docs/rendering.md).

## Ask a model for a layout

Give the model `oxidt_genui::prompt()` as the description of a `layout` text
field, along with the result it should show. Pass its answer to
`Registry::resolve`, or stream it through `LiveLayout`. See
[Layouts](docs/layouts.md) and the [benchmarks](BENCHMARKS.md).

## What your app decides

- **Access.** Pass only data the current user may see, and check again on
  every refresh.
- **Input.** Send model output through `Registry::resolve` or `Node<Show>`.
  Deserialize finished cards only from your own server.
- **Actions.** Layouts are read-only. Questions, forms and connections have
  their own entry points.

## Documentation

| Topic | Contents |
| --- | --- |
| [Views](docs/views.md) | Field selection, suggestions, metrics, time series, heatmaps and waterfalls |
| [Layouts](docs/layouts.md) | Compact syntax, errors, streaming, model instructions, app components |
| [Live data](docs/live.md) | Progress, streamed rows, refreshes and pinned dashboards |
| [Questions and forms](docs/forms.md) | Replies, dates, choices, ranges and connections |
| [Rendering](docs/rendering.md) | Formatting, styles, Topcoat, Dioxus and SwiftUI |
| [Gallery](docs/gallery.md) | Interactive examples and browser checks |
| [Upgrading](docs/upgrading.md) | Changes that need code edits |

## Develop

```sh
cargo test && cargo test --all-features
cargo test --manifest-path gallery/Cargo.toml --all-targets
swift test
```

Run `cargo run --locked --manifest-path gallery/Cargo.toml` and open
[the gallery](http://127.0.0.1:3101) to edit cards in the browser.

BotHub messages decode with `Card::decode(&message.role, &message.card)`. See
[Live data](docs/live.md#bothub-messages).
