//! Topcoat views. Apps supply their own translations, date formatting and actions.
mod form;
pub use form::{form_card, submission_card};
mod icons;
mod list;
pub use list::block_card;

use crate::live::Progress;
use crate::view::{View as Shown, number};
use ::topcoat::{
    context::Cx,
    view::{Child, Unescaped, view},
};

/// Render a job or row count. The host supplies the localized description.
pub fn progress_card(cx: &Cx, title: String, detail: String, progress: Progress) -> Child<'_> {
    Child::new(view! {
        <section
            class="max-w-xl rounded-xl border border-base-300 bg-base-100 p-4 text-sm"
        >
            <div class="flex items-center justify-between gap-3 font-medium">
                <h3>(&title)</h3>
                <span class="tabular-nums">
                    (progress.percent())
                    "%"
                </span>
            </div>
            <progress
                class=(if progress.complete() {
                    "progress progress-success my-3 block"
                } else {
                    "progress my-3 block"
                })
                aria-label=(&title)
                value=(progress.done())
                max=(progress.total())
            ></progress>
            <div
                class="flex items-center justify-between gap-3 text-xs text-base-content/70"
            >
                <p role="status">(&detail)</p>
                <span class="shrink-0 tabular-nums">
                    (format!("{} / {}", progress.done(), progress.total()))
                </span>
            </div>
        </section>
    })
}

fn bar_width(value: f64, most: f64) -> String {
    let fraction = if most > 0.0 { value.abs() / most } else { 0.0 };
    format!("width: {:.1}%", fraction * 100.0)
}

/// A line chart as SVG: one line, a dot per value that names it on hover.
/// Only numbers and escaped text go into the markup.
fn line_chart(view: &Shown, values: &[f64], cell: &impl Fn(&str) -> String) -> Unescaped<String> {
    let low = values.iter().copied().fold(f64::INFINITY, f64::min);
    let high = values.iter().copied().fold(f64::NEG_INFINITY, f64::max);
    let span = if high > low { high - low } else { 1.0 };
    let step = if values.len() > 1 {
        304.0 / (values.len() - 1) as f64
    } else {
        0.0
    };
    let at = |index: usize, value: f64| {
        (
            8.0 + step * index as f64,
            100.0 - (value - low) / span * 88.0,
        )
    };
    let escape = |text: &str| {
        text.replace('&', "&amp;")
            .replace('<', "&lt;")
            .replace('>', "&gt;")
    };
    let mut points = String::new();
    let mut dots = String::new();
    for (index, (row, value)) in view.rows.iter().zip(values).enumerate() {
        let (x, y) = at(index, *value);
        points.push_str(&format!("{x:.1},{y:.1} "));
        dots.push_str(&format!(
            "<circle cx=\"{x:.1}\" cy=\"{y:.1}\" r=\"4\" fill=\"currentColor\" stroke=\"var(--color-base-100)\" stroke-width=\"2\"><title>{}: {}</title></circle>",
            escape(&cell(&row[0])),
            escape(&row[1]),
        ));
    }
    Unescaped::new_unchecked(format!(
        "<svg viewBox=\"0 0 320 108\" class=\"w-full\" role=\"img\"><line x1=\"8\" x2=\"312\" y1=\"100\" y2=\"100\" stroke=\"currentColor\" stroke-opacity=\"0.15\"/><polyline points=\"{points}\" fill=\"none\" stroke=\"currentColor\" stroke-width=\"2\" stroke-linejoin=\"round\" stroke-linecap=\"round\"/>{dots}</svg>"
    ))
}

/// Render a view received from the server. An unfamiliar chart or unusable
/// numeric series can still be displayed as a table of the original values.
pub fn view_card<'a>(
    cx: &'a Cx,
    mut view: Shown,
    cell: impl Fn(&str) -> String + Send + Sync + 'a,
    translate: impl Fn(&str) -> String,
) -> Child<'a> {
    let width = view.columns.len();
    let mut values = Vec::new();
    let fits = !view.rows.is_empty()
        && view.rows.iter().all(|row| row.len() == width)
        && match view.kind.as_str() {
            "figures" => view.rows.len() == 1,
            "compare" => width >= 2 && (2..=4).contains(&view.rows.len()),
            "line" | "bar" if width == 2 => {
                values = view.rows.iter().filter_map(|row| number(&row[1])).collect();
                values.len() == view.rows.len()
            }
            "table" => true,
            _ => false,
        };
    if !fits {
        view.kind = "table".into();
    }
    let most = values.iter().map(|n| n.abs()).fold(0.0, f64::max);
    let more = (view.more > 0)
        .then(|| translate("{count} more not shown").replace("{count}", &view.more.to_string()));
    let figure_icons: Vec<Option<&'static str>> =
        view.icons.iter().map(|name| icons::figure(name)).collect();
    Child::new(view! {
        <figure
            class="max-w-xl rounded-xl border border-base-300 bg-base-100 p-4 text-sm"
        >
            <figcaption class="mb-3 font-medium">(&view.title)</figcaption>
            if view.kind == "table" {
                <div class="overflow-x-auto">
                    <table class="table table-sm">
                        <thead>
                            <tr>
                                for column in &view.columns {
                                    <th>(column)</th>
                                }
                            </tr>
                        </thead>
                        <tbody>
                            for row in &view.rows {
                                <tr>
                                    for text in row {
                                        <td>(cell(text))</td>
                                    }
                                </tr>
                            }
                        </tbody>
                    </table>
                </div>
            } else if view.kind == "figures" {
                <dl class="flex flex-wrap gap-x-8 gap-y-3">
                    for (at, (column, text)) in view
                        .columns
                        .iter()
                        .zip(&view.rows[0])
                        .enumerate() {
                        <div>
                            <dd
                                class="flex items-center gap-1.5 text-2xl font-semibold"
                            >
                                if let Some(Some(body)) = figure_icons.get(at) {
                                    <span class="text-base-content/50">
                                        (icons::icon(body, 18))
                                    </span>
                                }
                                (cell(text))
                            </dd>
                            <dt class="text-xs text-base-content/60">(column)</dt>
                        </div>
                    }
                </dl>
            } else if view.kind == "bar" {
                <p class="mb-2 text-xs text-base-content/60">(&view.columns[1])</p>
                <ul class="space-y-1.5">
                    for (row, value) in view.rows.iter().zip(&values) {
                        <li
                            class="grid grid-cols-[minmax(0,8rem)_1fr_auto] items-center gap-3"
                            title=(format!("{}: {}", cell(&row[0]), row[1]))
                        >
                            <span class="truncate text-base-content/70">
                                (cell(&row[0]))
                            </span>
                            <span class="h-2.5">
                                <span
                                    class=(if *value < 0.0 {
                                        "block h-full rounded-r bg-error/70"
                                    } else {
                                        "block h-full rounded-r bg-base-content/70"
                                    })
                                    style=(bar_width(*value, most))
                                ></span>
                            </span>
                            <span class="tabular-nums">(&row[1])</span>
                        </li>
                    }
                </ul>
            } else if view.kind == "compare" {
                <div class="overflow-x-auto">
                    <table class="table table-sm">
                        <thead>
                            <tr>
                                <td></td>
                                for row in &view.rows {
                                    <th class="font-semibold">(&row[0])</th>
                                }
                            </tr>
                        </thead>
                        <tbody>
                            for (at, column) in view.columns.iter().enumerate().skip(1) {
                                <tr>
                                    <th class="font-normal text-base-content/60">(column)</th>
                                    for row in &view.rows {
                                        <td>(cell(&row[at]))</td>
                                    }
                                </tr>
                            }
                        </tbody>
                    </table>
                </div>
            } else {
                <p class="mb-2 text-xs text-base-content/60">(&view.columns[1])</p>
                (line_chart(&view, &values, &cell))
                <p class="mt-1 flex justify-between text-xs text-base-content/60">
                    <span>
                        (format!("{}: {}", cell(&view.rows[0][0]), view.rows[0][1]))
                    </span>
                    if let Some(last) = view.rows.last() {
                        <span>(format!("{}: {}", cell(&last[0]), last[1]))</span>
                    }
                </p>
            }
            if let Some(more) = &more {
                <p class="mt-2 text-xs text-base-content/60">(more)</p>
            }
        </figure>
    })
}

/// Put this in the host's ordinary chat POST form. Native form submission
/// includes only the clicked button. Old cards have no submit controls.
pub fn decision_card(cx: &Cx, decision: crate::Decision, reply_label: Option<String>) -> Child<'_> {
    Child::new(view! {
        <fieldset
            class="min-w-0 max-w-xl rounded-xl border border-base-300 bg-base-100 p-4 text-sm"
        >
            <legend class="sr-only">(&decision.title)</legend>
            <p class="font-medium" aria-hidden="true">(&decision.title)</p>
            if let Some(label) = &reply_label {
                <p class="mt-1 text-xs text-base-content/70">(label)</p>
            }
            <div class="mt-3 flex flex-wrap gap-2">
                for choice in &decision.choices {
                    if reply_label.is_some() {
                        <button
                            type="submit"
                            name="text"
                            value=(choice)
                            class="btn btn-sm h-auto max-w-full whitespace-normal break-words py-2"
                        >
                            (choice)
                        </button>
                    } else {
                        <span
                            class="max-w-full break-words rounded-lg bg-base-200 px-3 py-1 text-base-content/70"
                        >
                            (choice)
                        </span>
                    }
                }
            </div>
        </fieldset>
    })
}

/// Only the host's missing-connection signal may offer a sign-in. This is
/// deliberately outside Card::decode. The login form lives on Connections.
pub fn connect_card<'a>(
    cx: &'a Cx,
    service: &str,
    chat: &str,
    translate: impl Fn(&str) -> String,
) -> Child<'a> {
    let title = match service {
        "mail" => translate("Connect your mailbox"),
        "calendar" => translate("Connect your calendar"),
        _ => return Child::default(),
    };
    let href = format!("/connections?add={service}&account=new&chat={chat}#guide");
    let note = translate("Enter your login in Connections. Your password stays out of chat.");
    let button = translate("Open Connections");
    Child::new(view! {
        <section
            class="max-w-xl rounded-xl border border-base-300 bg-base-100 p-4 text-sm"
        >
            <h3 class="font-medium">(title)</h3>
            <p class="mt-1 mb-3 text-base-content/70">(note)</p>
            <a class="btn btn-primary btn-sm" href=(href)>(button)</a>
        </section>
    })
}
