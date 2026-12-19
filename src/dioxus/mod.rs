//! Oxidt UI cards for Dioxus 0.7. The host chooses which actions are available.
mod builder;
pub use builder::*;
mod form;
pub use form::*;
mod view;
pub use view::*;

use crate::{
    Decision,
    blocks::{Action, Block, Status, Tone},
    layout,
    live::Progress,
};
use ::dioxus::prelude::*;

fn format_with(callback: Option<Callback<String, String>>, text: &str) -> String {
    match callback {
        Some(format) => format.call(text.into()),
        None => text.into(),
    }
}

/// Omit both optional props for history. A label alone uses the enclosing POST form.
#[component]
pub fn DecisionCard(
    decision: Decision,
    reply_label: Option<String>,
    on_reply: Option<EventHandler<String>>,
) -> Element {
    rsx! {
        fieldset { "data-genui": "decision", class: "min-w-0 max-w-xl rounded-xl border border-base-300 bg-base-100 p-4 text-sm",
            legend { class: "sr-only", "{decision.title}" }
            p { class: "font-medium", aria_hidden: "true", "{decision.title}" }
            if let Some(label) = &reply_label {
                p { class: "mt-1 text-xs text-base-content/70", "{label}" }
            }
            div { class: "mt-3 flex flex-wrap gap-2",
                for choice in decision.choices {
                    if on_reply.is_some() || reply_label.is_some() {
                        button {
                            class: "btn btn-sm h-auto max-w-full whitespace-normal break-words py-2",
                            r#type: if on_reply.is_some() { "button" } else { "submit" },
                            name: "text",
                            value: "{choice}",
                            onclick: {
                                let reply = choice.clone();
                                move |_| {
                                    if let Some(send) = on_reply {
                                        send.call(reply.clone());
                                    }
                                }
                            },
                            "{choice}"
                        }
                    } else {
                        span { class: "max-w-full break-words rounded-lg bg-base-200 px-3 py-1 text-base-content/70",
                            "{choice}"
                        }
                    }
                }
            }
        }
    }
}

#[component]
pub fn ProgressCard(title: String, detail: String, progress: Progress) -> Element {
    rsx! {
        section { "data-genui": "card", class: "max-w-xl rounded-xl border border-base-300 bg-base-100 p-4 text-sm",
            div { class: "flex items-center justify-between gap-3 font-medium",
                h3 { "{title}" }
                span { class: "tabular-nums", "{progress.percent()}%" }
            }
            progress {
                class: if progress.complete() { "progress progress-success my-3 block" } else { "progress my-3 block" },
                aria_label: "{title}",
                value: "{progress.done()}",
                max: "{progress.total()}",
            }
            div { class: "flex items-center justify-between gap-3 text-xs text-base-content/70",
                p { role: "status", "{detail}" }
                span { class: "shrink-0 tabular-nums", "{progress.done()} / {progress.total()}" }
            }
        }
    }
}

/// Only a missing service reported by the host should trigger this card.
#[component]
pub fn ConnectCard(
    service: String,
    chat: String,
    translate: Option<Callback<String, String>>,
) -> Element {
    let Some((title, href)) = layout::connection(&service, &chat) else {
        return rsx! {};
    };
    rsx! {
        section { "data-genui": "card", class: "max-w-xl rounded-xl border border-base-300 bg-base-100 p-4 text-sm",
            h3 { class: "font-medium", {format_with(translate, title)} }
            p { class: "mt-1 mb-3 text-base-content/70",
                {
                    format_with(
                        translate,
                        "Enter your login in Connections. Your password stays out of chat.",
                    )
                }
            }
            a { class: "btn btn-primary btn-sm", href,
                {format_with(translate, "Open Connections")}
            }
        }
    }
}

/// Actions are omitted unless the host supplies an authorized renderer.
#[component]
pub fn BlockCard(
    block: Block,
    format_day: Option<Callback<String, String>>,
    translate: Option<Callback<String, String>>,
    render_action: Option<Callback<Action, Element>>,
) -> Element {
    let Block::List(list) = block;
    rsx! {
        figure { "data-genui": "list", class: "max-w-xl rounded-xl border border-base-300 bg-base-100 text-sm",
            figcaption { class: "px-3 pt-3 pb-2",
                span { class: "block font-medium", "{list.title}" }
                for note in list.notes {
                    span { class: "block text-xs text-base-content/60", "{note}" }
                }
            }
            for group in list.groups {
                if let Some(day) = group.day {
                    p { class: "border-t border-base-300 bg-base-200/50 px-3 py-1 text-xs font-medium text-base-content/70",
                        {format_with(format_day, &day)}
                    }
                }
                ul { class: "divide-y divide-base-300 border-t border-base-300",
                    for item in group.items {
                        li { class: "flex items-center gap-3 px-3 py-2",
                            if item.time.is_some() || item.badge.is_some() {
                                span { class: "w-12 shrink-0 tabular-nums",
                                    if let Some(time) = item.time {
                                        span { class: if item.status == Some(Status::Cancelled) { "block line-through text-base-content/50" } else { "block font-medium" },
                                            "{time}"
                                        }
                                    }
                                    if let Some(until) = item.until {
                                        span { class: "block text-xs text-base-content/60",
                                            "{until}"
                                        }
                                    }
                                    if let Some(badge) = item.badge {
                                        span { class: if badge.tone == Tone::Bad { "block text-xs text-error" } else { "block text-xs text-base-content/60" },
                                            "{badge.text}"
                                        }
                                    }
                                }
                            }
                            span { class: "min-w-0 flex-1",
                                span { class: if item.status == Some(Status::Cancelled) { "block truncate line-through text-base-content/50" } else if item.strong { "block truncate font-semibold" } else { "block truncate" },
                                    "{item.title}"
                                }
                                if item.status == Some(Status::Cancelled) {
                                    span { class: "block text-xs font-medium text-error",
                                        {format_with(translate, "Cancelled")}
                                    }
                                } else if let Some(detail) = item.detail {
                                    span { class: if item.status == Some(Status::Changed) { "block text-xs font-medium text-warning" } else { "block text-xs text-base-content/60" },
                                        "{detail}"
                                    }
                                }
                            }
                            if let (Some(render), Some(action)) = (render_action, item.action) {
                                {render.call(action)}
                            }
                        }
                    }
                }
            }
        }
    }
}

/// Open the host's vault UI. The template supplies only visible labels.
#[component]
pub fn VaultCard(request: crate::VaultRequest, on_open: Option<EventHandler<()>>) -> Element {
    rsx! {
        section { "data-genui": "card", class: "max-w-xl rounded-xl border border-base-300 bg-base-100 p-4 text-sm",
            h3 { class: "font-medium", "{request.title}" }
            p { class: "mt-1 text-base-content/70", "{request.text}" }
            p { class: "my-3 font-medium", "{request.secret_label}" }
            button { class:"btn btn-primary btn-sm", r#type:"button", "data-genui-vault": "",
                onclick: move |_| { if let Some(open) = on_open { open.call(()) } }, "{request.button}" }
        }
    }
}
