use super::ViewCard;
use crate::{
    builder::{KINDS, inspect, suggest},
    metric::Goal,
    view::{MAX_COLUMNS, Show},
};
use ::dioxus::prelude::*;
use serde_json::Value;
use std::rc::Rc;

/// Controlled field picker and preview. Pass authorized sample data and
/// replace `layout` with the selection emitted by `onchange`. Saving, sharing
/// and refreshing the selection are host actions.
#[component]
pub fn GenUIBuilder(data: Rc<Value>, layout: Show, onchange: EventHandler<Show>) -> Element {
    let groups = inspect(&data);
    if groups.is_empty() {
        return rsx! {
            p { role: "status", class: "text-sm", "No fields to display." }
        };
    }
    let current = groups.iter().find(|g| g.rows == layout.rows);
    let columns = current.map_or(&[][..], |g| g.columns.as_slice());
    let rows = data.pointer(&layout.rows).unwrap_or(&Value::Null);
    let sample = rows.as_array().and_then(|a| a.first()).unwrap_or(rows);
    let mut proposal = suggest(current.map(std::slice::from_ref).unwrap_or(&groups)).unwrap();
    if !layout.title.trim().is_empty() {
        proposal.title.clone_from(&layout.title)
    }
    rsx! {
        div { class: "space-y-4 min-w-0", "data-genui": "builder",
            div { class: "grid sm:grid-cols-2 gap-3",
                label { class: "grid gap-1 text-sm",
                    "Title"
                    input {
                        class: "input w-full",
                        value: layout.title.clone(),
                        maxlength: "80",
                        oninput: {
                            let mut next = layout.clone();
                            move |e| {
                                next.title = e.value();
                                onchange.call(next.clone());
                            }
                        },
                    }
                }
                label { class: "grid gap-1 text-sm",
                    "View"
                    select {
                        class: "select w-full",
                        value: layout.kind.clone(),
                        onchange: {
                            let mut next = layout.clone();
                            move |e| {
                                next.kind = e.value();
                                next.goal = None;
                                next.pick.clear();
                                onchange.call(next.clone());
                            }
                        },
                        for kind in KINDS {
                            option { value: kind, selected: kind == layout.kind, "{kind}" }
                        }
                    }
                }
            }
            label { class: "grid gap-1 text-sm",
                "Rows"
                select {
                    class: "select w-full",
                    value: layout.rows.clone(),
                    onchange: {
                        let mut next = layout.clone();
                        move |e| {
                            next.rows = e.value();
                            next.columns.clear();
                            next.goal = None;
                            next.pick.clear();
                            onchange.call(next.clone());
                        }
                    },
                    if current.is_none() {
                        option { disabled: true, selected: true, "Choose rows" }
                    }
                    for g in &groups {
                        option {
                            value: g.rows.clone(),
                            selected: g.rows == layout.rows,
                            if g.rows.is_empty() {
                                "Root"
                            } else {
                                "{g.rows}"
                            }
                        }
                    }
                }
            }
            div {
                div { class: "flex items-center justify-between gap-2 mb-2",
                    p { class: "text-sm",
                        "Fields in display order · {layout.columns.len()}/{MAX_COLUMNS}"
                    }
                    button {
                        r#type: "button",
                        class: "btn btn-xs btn-ghost",
                        onclick: move |_| onchange.call(proposal.clone()),
                        "Suggest view"
                    }
                }
                div { class: "grid sm:grid-cols-2 gap-1 max-h-52 overflow-y-auto",
                    for key in columns {
                        {
                            let pos = layout.columns.iter().position(|k| k == key);
                            let value = sample
                                .pointer(&format!("/{key}"))
                                .map(|v| v.as_str().map(str::to_string).unwrap_or_else(|| v.to_string()))
                                .unwrap_or_default();
                            rsx! {
                                label {
                                    key: "{key}",
                                    class: "flex gap-2 min-w-0 items-center p-2 rounded-lg cursor-pointer",
                                    class: if pos.is_some() { "bg-primary/10" } else { "bg-base-200/60" },
                                    input {
                                        r#type: "checkbox",
                                        class: "checkbox checkbox-primary checkbox-sm",
                                        checked: pos.is_some(),
                                        disabled: pos.is_none() && layout.columns.len() >= MAX_COLUMNS,
                                        onchange: {
                                            let field = key.clone();
                                            let mut next = layout.clone();
                                            move |_| {
                                                if let Some(i) = next.columns.iter().position(|k| k == &field) {
                                                    next.columns.remove(i);
                                                } else if next.columns.len() < MAX_COLUMNS {
                                                    next.columns.push(field.clone())
                                                }
                                                onchange.call(next.clone());
                                            }
                                        },
                                    }
                                    span { class: "min-w-0 flex-1 text-sm",
                                        span { class: "block truncate", "{key}" }
                                        span { class: "block truncate text-xs text-base-content/60", "{value}" }
                                    }
                                    if let Some(i) = pos {
                                        span { class: "text-primary text-xs font-mono", "{i+1}" }
                                    }
                                }
                            }
                        }
                    }
                }
            }
            if layout.kind == "metric" {
                p { class: "text-xs text-base-content/65",
                    "Choose one number. For a series, you can select a date first. The last two readings are compared in source order, oldest first."
                }
                div { class: "flex gap-2 items-end",
                    label { class: "flex-1 min-w-0 grid gap-1 text-sm",
                        "Target"
                        select {
                            class: "select w-full",
                            onchange: {
                                let mut next = layout.clone();
                                move |e| {
                                    let n = next.goal.map(Goal::value).unwrap_or_default();
                                    next.goal = match e.value().as_str() {
                                        "min" => Some(Goal::AtLeast(n)),
                                        "max" => Some(Goal::AtMost(n)),
                                        _ => None,
                                    };
                                    onchange.call(next.clone());
                                }
                            },
                            option { value: "", selected: layout.goal.is_none(), "No target" }
                            option { value: "min", selected: matches!(layout.goal, Some(Goal::AtLeast(_))), "At least" }
                            option { value: "max", selected: matches!(layout.goal, Some(Goal::AtMost(_))), "At most" }
                        }
                    }
                    if let Some(goal) = layout.goal {
                        label { class: "flex-1 min-w-0 grid gap-1 text-sm",
                            "Value"
                            input {
                                class: "input w-full", r#type: "number", step: "any", value: goal.value().to_string(),
                                onchange: {
                                    let mut next = layout.clone();
                                    move |e| {
                                        if let Some(n) = crate::view::number(&e.value()) {
                                            next.goal = Some(match goal {
                                                Goal::AtLeast(_) => Goal::AtLeast(n),
                                                Goal::AtMost(_) => Goal::AtMost(n),
                                            });
                                            onchange.call(next.clone());
                                        } else {
                                            next.goal = None;
                                            onchange.call(next.clone());
                                        }
                                    }
                                },
                            }
                        }
                    }
                }
            }
            if layout.columns.is_empty() {
                p { class: "text-xs text-base-content/65",
                    "Choose fields to preview. For charts, pick a label first and a number second."
                }
            } else {
                match layout.render(&data) {
                    Ok(view) => rsx! {
                        div { class: "[&_figure]:max-w-none",
                            ViewCard { view }
                        }
                    },
                    Err(msg) => rsx! {
                        p { role: "alert", class: "text-sm text-warning", "{msg}" }
                    },
                }
            }
        }
    }
}
