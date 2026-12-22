//! Topcoat views. Apps supply their own translations, date formatting and actions.
mod charts;
pub use charts::chart_card;
mod form;
pub use form::{form_card, submission_card};
mod list;
pub use list::block_card;

use crate::icons;
use crate::layout::{
    bar_width, connection, format_rows, line_points, metric_display, prepare, raw,
};
use crate::live::Progress;
use crate::view::View as Shown;
use ::topcoat::{
    context::Cx,
    view::{Child, Unescaped, view},
};

/// Render a job or row count. The host supplies the localized description.
pub fn progress_card(cx: &Cx, title: String, detail: String, progress: Progress) -> Child<'_> {
    Child::new(view! {
        <section data-genui="card"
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

/// A line chart as SVG: one line, a dot per value that names it on hover.
/// Only numbers and escaped text go into the markup.
fn line_chart(values: &[f64], shown: &[Vec<String>]) -> Unescaped<String> {
    let escape = |text: &str| {
        text.replace('&', "&amp;")
            .replace('<', "&lt;")
            .replace('>', "&gt;")
    };
    let (points, positions) = line_points(values);
    let mut dots = String::new();
    for ((row, value), (x, y)) in shown.iter().zip(values).zip(positions) {
        dots.push_str(&format!(
            "<circle data-value=\"{value}\" cx=\"{x:.1}\" cy=\"{y:.1}\" r=\"4\" fill=\"currentColor\" stroke=\"var(--color-base-100)\" stroke-width=\"2\"><title>{}: {}</title></circle>",
            escape(&row[0]),
            escape(&row[1]),
        ));
    }
    Unescaped::new_unchecked(format!(
        "<svg viewBox=\"0 0 320 108\" class=\"w-full\" role=\"img\"><line x1=\"8\" x2=\"312\" y1=\"100\" y2=\"100\" stroke=\"currentColor\" stroke-opacity=\"0.15\"/><polyline points=\"{points}\" fill=\"none\" stroke=\"currentColor\" stroke-width=\"2\" stroke-linejoin=\"round\" stroke-linecap=\"round\"/>{dots}</svg>"
    ))
}

/// Render a view received from the server. An unfamiliar chart or unusable
/// numeric series can still be displayed as a table of the original values.
/// `cell` receives the column heading and the text of each cell, so the app
/// can show a price and a date differently.
pub fn view_card<'a>(
    cx: &'a Cx,
    mut view: Shown,
    cell: impl Fn(&str, &str) -> String,
    translate: impl Fn(&str) -> String,
) -> Child<'a> {
    let (values, most) = prepare(&mut view);
    let shown = format_rows(&view, &cell);
    let metric = metric_display(&view, &shown, &cell);
    let more = (view.more > 0)
        .then(|| translate("{count} more not shown").replace("{count}", &view.more.to_string()));
    let figure_icons: Vec<Option<&'static str>> =
        view.icons.iter().map(|name| icons::figure(name)).collect();
    Child::new(view! {
        <figure data-genui=(&view.kind)
            class="max-w-xl rounded-xl border border-base-300 bg-base-100 p-4 text-sm"
        >
            <figcaption class="mb-3 font-medium">(&view.title)</figcaption>
            if matches!(view.kind.as_str(), "line" | "bar") {
                <p class="mb-2 text-xs text-base-content/60">(&view.columns[1])</p>
            }
            if matches!(view.kind.as_str(), "table" | "line" | "bar") {
                <div data-genui-tools=""></div>
            }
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
                            for (row, source) in shown.iter().zip(&view.rows) {
                                <tr>
                                    for (text, source) in row.iter().zip(source) {
                                        <td data-value=(raw(source, text))>(text)</td>
                                    }
                                </tr>
                            }
                        </tbody>
                    </table>
                </div>
            } else if let Some(m) = &metric {
                <div class="flex items-center justify-between gap-3">
                    <div class="min-w-0">
                        <p class="text-xs text-base-content/60 truncate">
                            if !view.title.eq_ignore_ascii_case(view.columns.last().unwrap()) {
                                (view.columns.last().unwrap())
                                if view.columns.len() == 2 { " · " }
                            }
                            if view.columns.len() == 2 {
                                (&shown.last().unwrap()[0])
                            }
                        </p>
                        <p class=(format!("text-3xl font-semibold tabular-nums {}", m.color))>(&m.value)</p>
                    </div>
                    if !m.points.is_empty() {
                        <svg viewBox="0 0 320 108" class=(format!("w-2/5 {}",m.color)) role="img" aria-label="Trend">
                            <polyline points=(&m.points) fill="none" stroke="currentColor" stroke-width="6" stroke-linecap="round" stroke-linejoin="round"></polyline>
                        </svg>
                    }
                </div>
                if !m.comparison.is_empty() {
                    <p class="mt-1 text-xs tabular-nums">(&m.comparison)</p>
                }
                if !m.status.is_empty() {
                    <p class=(format!("mt-1 text-xs font-medium {}",m.color))>(&m.status)</p>
                }
            } else if view.kind == "figures" {
                <dl class="flex flex-wrap gap-x-8 gap-y-3">
                    for (at, (column, text)) in view
                        .columns
                        .iter()
                        .zip(&shown[0])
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
                                (text)
                            </dd>
                            <dt class="text-xs text-base-content/60">(column)</dt>
                        </div>
                    }
                </dl>
            } else if view.kind == "bar" {
                <ul class="space-y-1.5">
                    for (row, value) in shown.iter().zip(&values) {
                        <li
                            class="grid grid-cols-[minmax(0,8rem)_1fr_auto] items-center gap-3"
                            title=(format!("{}: {}", row[0], row[1]))
                        >
                            <span class="truncate text-base-content/70">
                                (&row[0])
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
                                for row in &shown {
                                    <th class="font-semibold">(&row[0])</th>
                                }
                            </tr>
                        </thead>
                        <tbody>
                            for (at, column) in view.columns.iter().enumerate().skip(1) {
                                <tr>
                                    <th class="font-normal text-base-content/60">(column)</th>
                                    for row in &shown {
                                        <td>(&row[at])</td>
                                    }
                                </tr>
                            }
                        </tbody>
                    </table>
                </div>
            } else {
                (line_chart(&values, &shown))
                <p class="mt-1 flex justify-between text-xs text-base-content/60">
                    <span>
                        (format!("{}: {}", shown[0][0], shown[0][1]))
                    </span>
                    if let Some(last) = shown.last() {
                        <span>(format!("{}: {}", last[0], last[1]))</span>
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
        <fieldset data-genui="decision"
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
    let Some((title, href)) = connection(service, chat) else {
        return Child::default();
    };
    let title = translate(title);
    let note = translate("Enter your login in Connections. Your password stays out of chat.");
    let button = translate("Open Connections");
    Child::new(view! {
        <section data-genui="card"
            class="max-w-xl rounded-xl border border-base-300 bg-base-100 p-4 text-sm"
        >
            <h3 class="font-medium">(title)</h3>
            <p class="mt-1 mb-3 text-base-content/70">(note)</p>
            <a class="btn btn-primary btn-sm" href=(href)>(button)</a>
        </section>
    })
}

/// Render a bound layout with the same formatting as standalone views.
pub fn composition_card<'a>(
    cx: &'a Cx,
    composition: crate::composition::Composition,
    cell: impl Fn(&str, &str) -> String + Clone,
    translate: impl Fn(&str) -> String + Clone,
) -> Child<'a> {
    use crate::composition::{Composition, Node};
    let (class, title, children) = match composition.0 {
        Node::View(view) => return view_card(cx, view, cell, translate),
        Node::Card { title, children } => (
            "grid min-w-0 gap-3 rounded-xl border border-base-300 bg-base-100 p-4",
            Some(title),
            children,
        ),
        Node::Row(children) => (
            "flex min-w-0 flex-wrap gap-3 [&>*]:min-w-0 [&>*]:flex-[1_1_10rem]",
            None,
            children,
        ),
        Node::Stack(children) => ("flex min-w-0 flex-col gap-3", None, children),
        Node::Grid(children) => (
            "grid min-w-0 grid-cols-[repeat(auto-fit,minmax(min(100%,12rem),1fr))] gap-3",
            None,
            children,
        ),
    };
    let cards: Vec<_> = children
        .into_iter()
        .map(|child| composition_card(cx, Composition(child), cell.clone(), translate.clone()))
        .collect();
    Child::new(view! {
        <div data-genui="layout" class=(class)>
            if let Some(title) = &title {
                <h3 class="font-semibold">(title)</h3>
            }
            for card in cards {
                (card)
            }
        </div>
    })
}

/// Bind `[data-genui-vault]` to the app's connection UI outside the chat form.
pub fn vault_card(cx: &Cx, request: crate::VaultRequest) -> Child<'_> {
    Child::new(view! {
        <section data-genui="card" class="max-w-xl rounded-xl border border-base-300 bg-base-100 p-4 text-sm">
            <h3 class="font-medium">(request.title)</h3>
            <p class="mt-1 text-base-content/70">(request.text)</p>
            <p class="my-3 font-medium">(request.secret_label)</p>
            <button type="button" class="btn btn-primary btn-sm" data-genui-vault="">
                (request.button)
            </button>
        </section>
    })
}
