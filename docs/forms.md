# Questions and forms

Ask for a reply, structured answers or a connection.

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
