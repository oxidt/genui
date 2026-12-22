# Gallery

Edit example cards in the browser and compare both web renderers.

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
