// Enhance only a host-selected subtree after rendering or hydration.
const mounted = new WeakMap();

function element(tag, text, className) {
  const node = document.createElement(tag);
  if (text !== undefined) node.textContent = text;
  if (className) node.className = className;
  return node;
}

function button(label, click) {
  const node = element("button", label);
  node.type = "button";
  node.onclick = click;
  return node;
}

function tableControls(table, tools, labels) {
  const body = table.tBodies[0];
  const rows = [...body.rows];
  const headers = [...table.tHead.rows[0].cells];
  const search = element("input");
  table.setAttribute("aria-label", tools.closest("figure").querySelector("figcaption").textContent);
  search.type = "search";
  search.placeholder = labels.filter ?? "Filter rows";
  search.setAttribute("aria-label", search.placeholder);
  // A filter inside a chat form must not send a reply.
  search.onkeydown = event => {
    if (event.key === "Enter") event.preventDefault();
  };
  const count = element("output");
  tools.append(search, count);
  search.oninput = () => {
    const query = search.value.trim().toLocaleLowerCase();
    let matches = 0;
    for (const row of rows) {
      row.hidden = ![...row.cells].some(cell => cell.textContent.toLocaleLowerCase().includes(query));
      if (!row.hidden) matches++;
    }
    count.value = matches + " / " + rows.length;
  };
  search.oninput();
  const collator = new Intl.Collator(undefined, {numeric: true, sensitivity: "base"});
  headers.forEach((header, index) => {
    header.scope = "col";
    header.replaceChildren(button(header.textContent, () => {
      const current = header.getAttribute("aria-sort");
      for (const th of headers) th.removeAttribute("aria-sort");
      if (current === "descending") return body.replaceChildren(...rows);
      const descending = current === "ascending";
      header.setAttribute("aria-sort", descending ? "descending" : "ascending");
      const value = row => row.cells[index]?.textContent.trim() ?? "";
      const numeric = rows.every(row => value(row) !== "" && Number.isFinite(Number(value(row))));
      const sorted = rows.slice().sort((a, b) => {
        const diff = numeric ? Number(value(a)) - Number(value(b)) : collator.compare(value(a), value(b));
        return descending ? -diff : diff;
      });
      body.replaceChildren(...sorted);
    }));
  });
}

function chartControls(chart, tools, labels) {
  const line = chart.localName === "svg";
  const points = [...chart.querySelectorAll(line ? "circle" : "li")];
  const names = points.map(p => line ? p.querySelector("title").textContent : p.title);
  const output = element("output");
  // Show the selected data point in context using only rows already on screen.
  const detail = element("ol", undefined, "gu-detail");
  detail.hidden = true;
  let pinned = -1;
  let scale = 1;
  const show = i => { output.value = names[i] ?? labels.inspect ?? "Select a value"; };
  const zoom = step => {
    scale = Math.max(1, Math.min(4, scale + step));
    chart.style.width = scale * 100 + "%";
    minus.disabled = scale === 1;
    plus.disabled = scale === 4;
    if (pinned >= 0) points[pinned].scrollIntoView({block: "nearest", inline: "center"});
  };
  const minus = button("−", () => zoom(-1));
  const plus = button("+", () => zoom(1));
  minus.setAttribute("aria-label", labels.zoomOut ?? "Zoom out");
  plus.setAttribute("aria-label", labels.zoomIn ?? "Zoom in");
  tools.append(output, minus, plus);
  show(-1);
  zoom(0);
  chart.setAttribute("role", "group");
  chart.setAttribute("aria-label", tools.closest("figure").querySelector("figcaption").textContent);
  // One tab stop per chart. Arrow keys move between individual data points.
  function focusPoint(index) {
    for (const [j, node] of points.entries()) node.setAttribute("tabindex", j === index ? "0" : "-1");
    points[index].focus();
  }
  points.forEach((point, i) => {
    point.setAttribute("role", "button");
    point.setAttribute("tabindex", i === 0 ? "0" : "-1");
    point.setAttribute("aria-label", names[i]);
    point.setAttribute("aria-pressed", "false");
    point.onpointerenter = point.onfocus = () => show(i);
    point.onpointerleave = point.onblur = () => show(pinned);
    point.onclick = () => {
      points[pinned]?.setAttribute("aria-pressed", "false");
      pinned = pinned === i ? -1 : i;
      point.setAttribute("aria-pressed", String(pinned === i));
      show(pinned);
      detail.replaceChildren();
      detail.hidden = pinned === -1;
      if (pinned >= 0) {
        for (let j = Math.max(0, i - 1); j <= Math.min(i + 1, points.length - 1); j++) {
          const item = element("li", names[j]);
          if (j === i) item.setAttribute("aria-current", "true");
          detail.append(item);
        }
      }
    };
    point.onkeydown = event => {
      const last = points.length - 1;
      switch (event.key) {
        case "ArrowRight": case "ArrowDown": focusPoint(Math.min(i + 1, last)); break;
        case "ArrowLeft": case "ArrowUp": focusPoint(Math.max(i - 1, 0)); break;
        case "Home": focusPoint(0); break;
        case "End": focusPoint(last); break;
        case "Enter": case " ": point.onclick(); break;
        case "Escape": points[pinned]?.onclick(); break;
        default: return;
      }
      event.preventDefault();
    };
  });
  return detail;
}

function resetForm(event) {
  const owner = event.currentTarget;
  queueMicrotask(() => {
    for (const card of owner.querySelectorAll('[data-genui="form"]')) {
      card.dispatchEvent(new Event("input"));
    }
  });
}

function formControls(form) {
  const fields = [...form.querySelectorAll("[data-genui-field]")];
  const sync = () => {
    for (const field of fields) {
      const condition = field.dataset.genuiWhen;
      if (condition) {
        const [index, choice] = condition.split(":");
        const source = fields[index];
        const selected = source.querySelectorAll('input[type="checkbox"]')[choice];
        field.hidden = field.disabled = source.disabled || !selected.checked;
      }
      const range = field.querySelector('input[type="range"]');
      if (range) {
        const output = field.querySelector("output");
        output.hidden = false;
        output.value = range.value;
      }
    }
  };
  sync();
  if (fields.some(f => f.dataset.genuiWhen)) form.querySelector('button[type="submit"]').disabled = false;
  form.addEventListener("input", sync);
  form.form?.addEventListener("reset", resetForm);
  return () => form.removeEventListener("input", sync);
}

// Keep the renderer-owned nodes intact, including the original table's row order.
// Re-enhancing a changed snapshot drops previous filters and selections.
export function enhance(root, labels = {}) {
  for (const card of root.querySelectorAll("[data-genui]")) {
    mounted.get(card)?.();
    if (card.dataset.genui === "form") {
      mounted.set(card, formControls(card));
      continue;
    }
    const slot = card.querySelector(":scope > [data-genui-tools]");
    if (!slot) continue;
    const table = card.dataset.genui === "table";
    const source = card.querySelector(table ? ":scope > .overflow-x-auto" : ":scope > :is(ul,svg)");
    if (!source) continue;
    const tools = element("div", undefined, "gu-tools");
    const scroll = element("div", undefined, "gu-scroll");
    const copy = source.cloneNode(true);
    scroll.append(copy);
    slot.replaceChildren(tools, scroll);
    if (table) tableControls(copy.querySelector("table"), tools, labels);
    else slot.append(chartControls(copy, tools, labels));
    source.style.display = "none";
    const reset = () => {
      observer.disconnect();
      source.style.removeProperty("display");
      slot.replaceChildren();
      mounted.delete(card);
    };
    // Never leave stale values on screen when a framework patches the original.
    const observer = new MutationObserver(reset);
    observer.observe(card, {childList: true});
    observer.observe(source, {subtree: true, childList: true, characterData: true, attributes: true});
    mounted.set(card, reset);
  }
}
