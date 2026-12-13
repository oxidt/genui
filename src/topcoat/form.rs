use crate::form::{AnswerValue, Field, Form, Submission};
use topcoat::view::Child;
use topcoat::{context::Cx, view::view};

/// Render inside a host-owned form. Only the host chooses the submit label and destination.
pub fn form_card(cx: &Cx, form: Form, submit_label: String) -> Child<'_> {
    Child::new(view! {
        <fieldset data-genui="form"
            class="min-w-0 max-w-xl rounded-xl border border-base-300 bg-base-100 p-5 text-sm"
        >
            <legend class="sr-only">(form.title())</legend>
            <p class="font-semibold" aria-hidden="true">(form.title())</p>
            for (index, field) in form.fields().iter().enumerate() {
                let name = format!("field_{index}");
                let trigger = form.trigger(index);
                <fieldset class="mt-4 min-w-0" data-genui-field=(&name)
                    data-genui-when=(trigger.as_deref().unwrap_or_default())
                    disabled=(trigger.is_some()) hidden=(trigger.is_some())>
                    match field {
                        Field::Date { label } => {
                            <label class="block">
                                <span
                                    class="mb-2 block text-xs font-medium text-base-content/70"
                                >
                                    (label)
                                </span>
                                <input
                                    class="input w-full min-w-0"
                                    type="date"
                                    min="0001-01-01"
                                    max="9999-12-31"
                                    name=(&name)
                                    required=""
                                >
                            </label>
                        }
                        Field::Multi { label, choices } => {
                            <fieldset class="min-w-0">
                                <legend
                                    class="mb-2 text-xs font-medium text-base-content/70"
                                >
                                    (label)
                                </legend>
                                <div class="flex flex-wrap gap-2">
                                    for choice in choices {
                                        <label
                                            class="flex min-w-0 cursor-pointer items-center gap-2 rounded-lg border border-base-300 px-3 py-2 has-checked:border-base-content has-checked:bg-base-200"
                                        >
                                            <input
                                                type="checkbox"
                                                class="checkbox checkbox-sm shrink-0"
                                                name=(&name)
                                                value=(choice)
                                            >
                                            <span class="min-w-0 break-words">(choice)</span>
                                        </label>
                                    }
                                </div>
                            </fieldset>
                        }
                        Field::Range { label, min, max } => {
                            <div
                                class="flex items-center justify-between text-xs font-medium"
                            >
                                <span class="text-base-content/70">(label)</span>
                                <output class="tabular-nums" hidden=""></output>
                            </div>
                            <div
                                class="mt-2 flex items-center gap-3 text-xs tabular-nums"
                            >
                                <span>(min)</span>
                                <input
                                    type="range"
                                    class="min-w-0 flex-1 cursor-pointer accent-accent"
                                    aria-label=(label)
                                    name=(&name)
                                    min=(min)
                                    max=(max)
                                >
                                <span>(max)</span>
                            </div>
                        }
                    }
                </fieldset>
            }
            <button disabled=(form.is_conditional()) type="submit" class="btn btn-primary btn-sm mt-5">
                (submit_label)
            </button>
        </fieldset>
    })
}

/// A completed reply contains only the validated labels and values.
pub fn submission_card(cx: &Cx, submission: Submission) -> Child<'_> {
    Child::new(view! {
        <figure data-genui="receipt"
            class="max-w-xl rounded-xl border border-base-300 bg-base-100 p-5 text-sm"
        >
            <figcaption class="font-semibold">(&submission.title)</figcaption>
            <dl class="mt-2 divide-y divide-base-300">
                for answer in &submission.answers {
                    <div class="flex flex-wrap justify-between gap-2 py-2">
                        <dt class="text-base-content/70">(&answer.label)</dt>
                        <dd class="font-medium">
                            (match &answer.value {
                                AnswerValue::Date(date) => date.clone(),
                                AnswerValue::Multi(choices) => choices.join(", "),
                                AnswerValue::Range(n) => n.to_string(),
                            })
                        </dd>
                    </div>
                }
            </dl>
        </figure>
    })
}
