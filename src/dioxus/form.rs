use crate::form::{AnswerValue, Field, Form, Submission};
use ::dioxus::prelude::*;

/// With a callback this owns its form and validates the reply. Otherwise it
/// renders fields for the host's POST form, just like the Topcoat renderer.
#[component]
pub fn FormCard(
    form: Form,
    submit_label: String,
    on_submit: Option<EventHandler<Submission>>,
) -> Element {
    let mut error = use_signal(String::new);
    let fields = rsx! {
        fieldset { "data-genui": "form", class: "min-w-0 max-w-xl rounded-xl border border-base-300 bg-base-100 p-5 text-sm",
            legend { class: "sr-only", "{form.title()}" }
            p { class: "font-semibold", aria_hidden: "true", "{form.title()}" }
            for (index, field) in form.fields().iter().enumerate() {
                fieldset {
                    key: "{index}-{field.label()}",
                    class: "mt-4 min-w-0",
                    "data-genui-when": form.trigger(index),
                    hidden: form.condition(index).is_some(),
                    disabled: form.condition(index).is_some(),
                    "data-genui-field": "field_{index}",
                    match field {
                        Field::Date { label } => rsx! {
                            label { class: "block",
                                span { class: "mb-2 block text-xs font-medium text-base-content/70", "{label}" }
                                input {
                                    class: "input w-full min-w-0",
                                    r#type: "date",
                                    min: "0001-01-01",
                                    max: "9999-12-31",
                                    name: "field_{index}",
                                    required: true,
                                }
                            }
                        },
                        Field::Multi { label, choices } => rsx! {
                            fieldset { class: "min-w-0",
                                legend { class: "mb-2 text-xs font-medium text-base-content/70", "{label}" }
                                div { class: "flex flex-wrap gap-2",
                                    for choice in choices {
                                        label {
                                            key: "{choice}",
                                            class: "flex min-w-0 cursor-pointer items-center gap-2 rounded-lg border border-base-300 px-3 py-2 has-checked:border-base-content has-checked:bg-base-200",
                                            input {
                                                class: "checkbox checkbox-sm shrink-0",
                                                r#type: "checkbox",
                                                name: "field_{index}",
                                                value: "{choice}",
                                            }
                                            span { class: "min-w-0 break-words", "{choice}" }
                                        }
                                    }
                                }
                            }
                        },
                        Field::Range { label, min, max } => rsx! {
                            Slider {
                                key: "{min}-{max}",
                                index,
                                label: label.clone(),
                                min: *min,
                                max: *max,
                            }
                        },
                    }
                }
            }
            if !error.read().is_empty() {
                p { role: "alert", class: "mt-3 text-error", "{error}" }
            }
            button { disabled: form.is_conditional(), r#type: "submit", class: "btn btn-primary btn-sm mt-5", "{submit_label}" }
        }
    };
    let Some(submit) = on_submit else {
        return fields;
    };
    rsx! {
        form {
            oninput: move |_| error.set(String::new()),
            onsubmit: move |event| {
                event.prevent_default();
                let pairs: Vec<_> = event
                    .values()
                    .into_iter()
                    .filter_map(|(name, value)| {
                        match value {
                            ::dioxus::html::FormValue::Text(text) => Some((name, text)),
                            _ => None,
                        }
                    })
                    .collect();
                match form.submit(&pairs) {
                    Ok(reply) => submit.call(reply),
                    Err(message) => error.set(message),
                }
            },
            {fields}
        }
    }
}

#[component]
fn Slider(index: usize, label: String, min: i32, max: i32) -> Element {
    let mut value =
        use_signal(|| (i64::from(min) + (i64::from(max) - i64::from(min) + 1) / 2).to_string());
    rsx! {
        div { class: "flex items-center justify-between text-xs font-medium",
            span { class: "text-base-content/70", "{label}" }
            output { class: "tabular-nums", "{value}" }
        }
        div { class: "mt-2 flex items-center gap-3 text-xs tabular-nums",
            span { "{min}" }
            input {
                r#type: "range",
                class: "min-w-0 flex-1 cursor-pointer accent-accent",
                aria_label: label,
                name: "field_{index}",
                min: "{min}",
                max: "{max}",
                value: "{value}",
                oninput: move |event| value.set(event.value()),
            }
            span { "{max}" }
        }
    }
}

#[component]
pub fn SubmissionCard(submission: Submission) -> Element {
    rsx! {
        figure { "data-genui": "receipt", class: "max-w-xl rounded-xl border border-base-300 bg-base-100 p-5 text-sm",
            figcaption { class: "font-semibold", "{submission.title}" }
            dl { class: "mt-2 divide-y divide-base-300",
                for answer in submission.answers {
                    div { class: "flex flex-wrap justify-between gap-2 py-2",
                        dt { class: "text-base-content/70", "{answer.label}" }
                        dd { class: "font-medium",
                            {
                                match answer.value {
                                    AnswerValue::Date(date) => date,
                                    AnswerValue::Multi(choices) => choices.join(", "),
                                    AnswerValue::Range(n) => n.to_string(),
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}
