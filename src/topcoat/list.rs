use crate::blocks::{Action, Block, Status, Tone};
use ::topcoat::{
    context::Cx,
    view::{Child, View, view},
};

/// The host decides which actions to offer. Use `|_| ()` for read-only lists.
pub fn block_card<'a, V: View + 'a>(
    cx: &'a Cx,
    block: Block,
    format_day: impl Fn(&str) -> String + Send + Sync + 'a,
    translate: impl Fn(&str) -> String,
    render_action: impl Fn(Action) -> V + Send + Sync + 'a,
) -> Child<'a> {
    let cancelled = translate("Cancelled");
    let Block::List(list) = block;
    Child::new(view! {
        <figure data-genui="list" class="max-w-xl rounded-xl border border-base-300 bg-base-100 text-sm">
            <figcaption class="px-3 pt-3 pb-2">
                <span class="block font-medium">(&list.title)</span>
                for note in &list.notes {
                    <span class="block text-xs text-base-content/60">(note)</span>
                }
            </figcaption>
            for group in &list.groups {
                if let Some(day) = &group.day {
                    <p
                        class="border-t border-base-300 bg-base-200/50 px-3 py-1 text-xs font-medium text-base-content/70"
                    >
                        (format_day(day))
                    </p>
                }
                <ul class="divide-y divide-base-300 border-t border-base-300">
                    for item in &group.items {
                        <li class="flex items-center gap-3 px-3 py-2">
                            if item.time.is_some() || item.badge.is_some() {
                                <span class="w-12 shrink-0 tabular-nums">
                                    if let Some(time) = &item.time {
                                        <span
                                            class=(if item.status == Some(Status::Cancelled) {
                                                "block line-through text-base-content/50"
                                            } else {
                                                "block font-medium"
                                            })
                                        >
                                            (time)
                                        </span>
                                    }
                                    if let Some(until) = &item.until {
                                        <span class="block text-xs text-base-content/60">
                                            (until)
                                        </span>
                                    }
                                    if let Some(badge) = &item.badge {
                                        <span
                                            class=(match badge.tone {
                                                Tone::Bad => "block text-xs text-error",
                                                Tone::Neutral => "block text-xs text-base-content/60",
                                            })
                                        >
                                            (&badge.text)
                                        </span>
                                    }
                                </span>
                            }
                            <span class="min-w-0 flex-1">
                                <span
                                    class=(if item.status == Some(Status::Cancelled) {
                                        "block truncate line-through text-base-content/50"
                                    } else if item.strong {
                                        "block truncate font-semibold"
                                    } else {
                                        "block truncate"
                                    })
                                >
                                    (&item.title)
                                </span>
                                if item.status == Some(Status::Cancelled) {
                                    <span class="block text-xs font-medium text-error">
                                        (&cancelled)
                                    </span>
                                } else if let Some(detail) = &item.detail {
                                    <span
                                        class=(if item.status == Some(Status::Changed) {
                                            "block text-xs font-medium text-warning"
                                        } else {
                                            "block text-xs text-base-content/60"
                                        })
                                    >
                                        (detail)
                                    </span>
                                }
                            </span>
                            if let Some(action) = &item.action {
                                (Child::new(render_action(action.clone())))
                            }
                        </li>
                    }
                </ul>
            }
        </figure>
    })
}
