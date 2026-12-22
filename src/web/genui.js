// Enhance only a host-selected subtree after rendering or hydration.
const mounted = new WeakMap();
// The cards each root held last time, to recognize them after a replacement.
const enhanced = new WeakMap();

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
      // data-value holds the source text of a cell that the app formatted.
      const value = row => (row.cells[index]?.dataset.value ?? row.cells[index]?.textContent ?? "").trim();
      const numeric = rows.every(row => value(row) !== "" && Number.isFinite(Number(value(row))));
      const sorted = rows.slice().sort((a, b) => {
        const diff = numeric ? Number(value(a)) - Number(value(b)) : collator.compare(value(a), value(b));
        return descending ? -diff : diff;
      });
      body.replaceChildren(...sorted);
    }));
  });
}

function pointX(width, index, count) {
  return count === 1 ? width / 2 : 16 + (width - 32) * index / (count - 1);
}

// The renderers end every point title with ": " and the value as the app shows
// it. data-value holds the number itself.
// Keep the value axis outside the scrolling plot and draw in CSS pixels so
// horizontal zoom never stretches the dots, strokes or labels.
function lineAxes(chart, points, names) {
  const scroll = chart.parentElement;
  const plot = element("div", undefined, "gu-plot");
  const axis = element("div", undefined, "gu-axis");
  scroll.replaceWith(plot);
  plot.append(axis, scroll);
  const values = points.map(point => Number(point.dataset.value));
  const low = Math.min(...values);
  const high = Math.max(...values);
  const ticks = [high];
  if (high !== low) {
    // Round only the inner grid lines, keeping the exact range of the data.
    const step = (high - low) / 3;
    const decimals = Math.min(100, Math.max(0, -Math.floor(Math.log10(step))));
    ticks.push(Number((high - step).toFixed(decimals)), Number((low + step).toFixed(decimals)), low);
  }
  const yAt = value => low === high ? 76 : 12 + 128 * (high - value) / (high - low);
  const grid = chart.querySelector("line");
  chart.removeAttribute("viewBox");
  chart.style.height = "176px";
  for (const value of ticks) {
    const label = element("span", String(value));
    const y = yAt(value);
    label.style.top = y + "px";
    axis.append(label);
    const rule = grid.cloneNode();
    rule.setAttribute("x1", "0");
    rule.setAttribute("x2", "100%");
    rule.setAttribute("y1", y);
    rule.setAttribute("y2", y);
    grid.before(rule);
  }
  grid.remove();
  const labels = names.map(name => {
    const text = document.createElementNS(chart.namespaceURI, "text");
    text.textContent = name.slice(0, name.lastIndexOf(": "));
    text.setAttribute("y", 166);
    text.setAttribute("aria-hidden", "true");
    chart.append(text);
    return text;
  });
  const draw = () => {
    const width = chart.clientWidth;
    if (!width) return;
    const sizes = labels.map(text => text.getComputedTextLength());
    let nextLabel = 0;
    const coordinates = points.map((point, i) => {
      const x = pointX(width, i, points.length);
      const y = yAt(values[i]);
      point.setAttribute("cx", x);
      point.setAttribute("cy", y);
      const text = labels[i];
      const size = sizes[i];
      const center = Math.max(size / 2, Math.min(x, width - size / 2));
      text.setAttribute("x", center);
      const fits = center - size / 2 >= nextLabel && size <= width;
      text.style.visibility = fits ? "" : "hidden";
      if (fits) nextLabel = center + size / 2 + 6;
      return x + "," + y;
    });
    chart.querySelector("polyline").setAttribute("points", coordinates.join(" "));
  };
  const observer = new ResizeObserver(draw);
  observer.observe(chart);
  draw();
  return observer;
}

function dragToPan(scroll) {
  // Touch scrolling is native. Capture a mouse drag only after it moves,
  // so a click on a point still pins it.
  scroll.onpointerdown = event => {
    if (event.pointerType !== "mouse" || event.button || scroll.scrollWidth <= scroll.clientWidth) return;
    const start = event.clientX;
    const left = scroll.scrollLeft;
    scroll.onpointermove = move => {
      if (move.buttons !== 1 || move.pointerId !== event.pointerId) return;
      if (Math.abs(start - move.clientX) < 4 && !scroll.hasPointerCapture(event.pointerId)) return;
      scroll.setPointerCapture(event.pointerId);
      scroll.scrollLeft = left + start - move.clientX;
    };
    scroll.onpointerup = scroll.onpointercancel = scroll.onpointerleave = () => {
      scroll.onpointermove = null;
    };
  };
}

function chartControls(chart, tools, labels) {
  const line = chart.localName === "svg";
  const points = [...chart.querySelectorAll(line ? "circle" : "li")];
  const names = points.map(p => line ? p.querySelector("title").textContent : p.title);
  const output = element("output");
  let pinned = -1;
  let scale = 1;
  const show = i => { output.value = names[i] ?? labels.inspect ?? "Select a value"; };
  tools.append(output);
  show(-1);
  const scroll = chart.parentElement;
  const axes = line ? lineAxes(chart, points, names) : null;
  if (points.length > 5) {
    const minus = button("−", () => zoom(scale - 1));
    const plus = button("+", () => zoom(scale + 1));
    const reset = button(labels.resetZoom ?? "Reset zoom", () => zoom(1));
    minus.setAttribute("aria-label", labels.zoomOut ?? "Zoom out");
    plus.setAttribute("aria-label", labels.zoomIn ?? "Zoom in");
    tools.append(minus, plus, reset);
    function zoom(next) {
      const center = scroll.clientWidth / 2;
      const anchor = (scroll.scrollLeft + center) / chart.clientWidth;
      scale = next;
      chart.style.width = scale * 100 + "%";
      const focus = line && pinned >= 0 ? pointX(chart.clientWidth, pinned, points.length)
        : anchor * chart.clientWidth;
      scroll.scrollLeft = focus - center;
      scroll.classList.toggle("gu-pan", scale > 1);
      minus.disabled = scale === 1;
      plus.disabled = scale === 4;
      reset.hidden = scale === 1;
    }
    zoom(1);
    dragToPan(scroll);
  }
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
  return axes;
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

// Build the controls once. A fresh but identical card adopts the same nodes.
function buildTools(card, slot, copy, labels) {
  const tools = element("div", undefined, "gu-tools");
  const scroll = element("div", undefined, "gu-scroll");
  scroll.append(copy);
  slot.replaceChildren(tools, scroll);
  const axes = card.dataset.genui === "table"
    ? tableControls(copy.querySelector("table"), tools, labels)
    : chartControls(copy, tools, labels);
  const ui = {nodes: [...slot.childNodes], axes, offsets: new Map(), focused: null};
  // Leaving the document loses scroll offsets and focus, so remember both.
  for (const node of ui.nodes) {
    node.addEventListener("scroll", event => ui.offsets.set(event.target, event.target.scrollLeft), true);
    node.addEventListener("focusin", event => { ui.focused = event.target; });
    // Browsers also report focusout just before a removal. Decide afterwards.
    node.addEventListener("focusout", ({target}) => queueMicrotask(() => {
      if (target.isConnected && ui.focused === target && target.getRootNode().activeElement !== target) ui.focused = null;
    }));
  }
  return ui;
}

function adopt(slot, ui) {
  const {focused} = ui;
  slot.replaceChildren(...ui.nodes);
  for (const [node, left] of ui.offsets) node.scrollLeft = left;
  // Never take focus back from something the reader has moved on to.
  if (focused && document.activeElement === document.body) focused.focus({preventScroll: true});
}

// Keep the renderer-owned nodes intact, including the original table's row order.
// A card whose content is unchanged keeps its filter, sort, zoom and selection,
// even when the host replaced its nodes. Changed content starts fresh.
export function enhance(root, labels = {}) {
  const replaced = (enhanced.get(root) ?? []).filter(old => mounted.get(old.card) === old && !root.contains(old.card));
  const current = [];
  for (const card of root.querySelectorAll("[data-genui]")) {
    const previous = mounted.get(card);
    if (card.dataset.genui === "form") {
      previous?.reset();
      mounted.set(card, {reset: formControls(card)});
      continue;
    }
    const slot = card.querySelector(":scope > [data-genui-tools]");
    const path = card.dataset.genui === "table" ? ":scope > .overflow-x-auto" : ":scope > :is(ul,svg)";
    const source = slot && card.querySelector(path);
    if (!source) {
      previous?.reset();
      continue;
    }
    // Compare the whole card as rendered, without our controls.
    const plain = card.cloneNode(true);
    plain.querySelector(":scope > [data-genui-tools]").replaceChildren();
    const copy = plain.querySelector(path);
    copy.style.removeProperty("display");
    if (!copy.getAttribute("style")) copy.removeAttribute("style");
    const key = JSON.stringify([plain.outerHTML, labels]);
    let ui;
    if (previous?.key === key) {
      ui = previous.ui;
      previous.observer.disconnect();
      if (ui.nodes[0].parentNode !== slot) adopt(slot, ui);
    } else {
      previous?.reset();
      const at = replaced.findIndex(old => old.key === key);
      if (at >= 0) {
        const [old] = replaced.splice(at, 1);
        old.observer.disconnect();
        mounted.delete(old.card);
        ui = old.ui;
        adopt(slot, ui);
      } else ui = buildTools(card, slot, copy, labels);
    }
    source.style.display = "none";
    // Never leave stale values on screen when a framework patches the original.
    const reset = () => {
      observer.disconnect();
      ui.axes?.disconnect();
      source.style.removeProperty("display");
      slot.replaceChildren();
      mounted.delete(card);
    };
    const observer = new MutationObserver(reset);
    observer.observe(card, {childList: true});
    observer.observe(source, {subtree: true, childList: true, characterData: true, attributes: true});
    const entry = {card, key, ui, observer, reset};
    mounted.set(card, entry);
    current.push(entry);
  }
  for (const old of replaced) old.reset();
  enhanced.set(root, current);
}
