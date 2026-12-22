# Upgrading

## Unreleased

- Cell formatters receive the column heading first. In Topcoat, replace
  `str::to_owned` with `|_, text| text.into()` as the third argument of
  `view_card` and `composition_card`. In Dioxus, `format_cell` takes
  `(column, text)`. See [Formatting cells](rendering.md#formatting-cells).
- Formatters also run on chart values, metric values and targets, which used
  to show the source text.
- Serve the new `STYLESHEET` and `INTERACTIONS` together with the new
  renderer. The script reads chart values from the updated markup.
- A line with more than 50 rows shows the last 50, not the first.
- `ValidationError::Binding` has the new fields `name` and `available`, and
  `ValidationError` is no longer `Copy`.
- `ViewKind` has the new variant `Metric`. A registered component can no
  longer be called `Metric`.

## 0.8

Add `goal: None` to Rust literals for `Show` and `View`. Existing serialized
selections still work.

## 0.2

The new `Card::Layout` variant requires a match arm in exhaustive matches.
Render a validated snapshot with `composition_card` or `CompositionCard`.
