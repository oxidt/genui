// Run on the gallery page with agent-browser eval --stdin < gallery/tests/cards.js
(async () => {
  const {enhance} = await import("/genui.js");
  const examples = await (await fetch("/examples.json")).json();
  const host = document.createElement("div");
  host.style.width = "320px";
  document.body.append(host);
  // No theme, preflight or utility CSS can leak into this isolated card.
  const shadow = host.attachShadow({mode: "open"});
  const css = document.createElement("style");
  css.textContent = await (await fetch("/genui.css")).text();
  const root = document.createElement("form");
  shadow.append(css, root);
  const el = selector => root.querySelector(selector);
  function check(condition, message) {
    if (!condition) throw Error(message);
  }
  try {
    for (const dioxus of [false, true]) {
      async function render(name) {
        const response = await fetch("/preview?dioxus=" + dioxus, {
          method: "POST", body: JSON.stringify(examples[name])
        });
        check(response.ok, name);
        root.innerHTML = await response.text();
        enhance(root);
        check(root.scrollWidth <= 320, name + " overflows");
      }
      await render("list");
      check(getComputedStyle(el("li")).paddingLeft === "12px", "list padding");
      await render("table");
      check(getComputedStyle(el("td")).paddingLeft === "12px", "cell padding");
      check(el("table").getAttribute("aria-label") === el("figcaption").textContent, "named table");
      const filter = el("input");
      filter.value = "kIeL";
      filter.dispatchEvent(new Event("input"));
      check(el("output").value === "1 / 3" && ![...new FormData(root)].length, "local filter");
      filter.value = "";
      filter.dispatchEvent(new Event("input"));
      for (const platform of ["4", "12", "4"]) {
        el("th:last-child button").click();
        check(el("tbody td:last-child").textContent === platform, "numeric sort");
      }
      el("figure > .overflow-x-auto td").textContent = "Updated";
      await Promise.resolve();
      check(!el(".gu-tools") && el("td").textContent === "Updated", "no stale copy");

      for (const name of ["bar", "line"]) {
        await render(name);
        const point = el('[role="button"]');
        const heightBefore = root.offsetHeight;
        point.dispatchEvent(new Event("pointerenter"));
        check(el("output").value === point.getAttribute("aria-label"), "inspect");
        point.dispatchEvent(new KeyboardEvent("keydown", {key: "Enter"}));
        point.dispatchEvent(new Event("pointerleave"));
        check(point.getAttribute("aria-pressed") === "true", "pin");
        check(el("output").value === point.getAttribute("aria-label") && root.offsetHeight === heightBefore, "stable pinned readout");
        if (name === "line") {
          const style = getComputedStyle(point);
          check(style.fill !== style.stroke && style.r === "6px", "selected point stays visible");
          check(el(".gu-axis").textContent.includes("134") && el(".gu-scroll text").textContent === "Mon", "line axes");
        }
        point.dispatchEvent(new KeyboardEvent("keydown", {key: "ArrowRight"}));
        check(shadow.activeElement === el('[role="button"][tabindex="0"]') && shadow.activeElement !== point, "roving focus");
        shadow.activeElement.dispatchEvent(new KeyboardEvent("keydown", {key: "Escape"}));
        check(point.getAttribute("aria-pressed") === "false" && el("output").value === "Select a value", "unpin");
        const plus = el('[aria-label="Zoom in"]');
        if (name === "bar") {
          check(!plus, "no zoom on short series");
          continue;
        }
        const scroll = el(".gu-scroll");
        const svg = el(".gu-scroll svg");
        const height = svg.clientHeight;
        const middle = svg.querySelector("circle:nth-of-type(4)");
        middle.dispatchEvent(new MouseEvent("click"));
        plus.click();
        await new Promise(resolve => requestAnimationFrame(() => requestAnimationFrame(resolve)));
        check(scroll.scrollWidth > scroll.clientWidth && root.scrollWidth <= 320, "zoom");
        check(svg.clientHeight === height && middle.getBoundingClientRect().width === 12, "fixed height and point size");
        const center = scroll.getBoundingClientRect().left + scroll.clientWidth / 2;
        check(Math.abs(middle.getBoundingClientRect().left + 6 - center) < 2, "center pinned point");
        el(".gu-tools button:last-child").click();
        check(scroll.scrollLeft === 0 && scroll.scrollWidth === scroll.clientWidth, "reset zoom");
      }
      await render("survey");
      const train = el('input[value="Train"]');
      const visible = () => new FormData(root).has("field_3");
      check(!visible(), "hidden answer");
      train.click();
      check(visible(), "show follow-up");
      train.click();
      check(!visible(), "close follow-up");
      train.click();
      root.reset();
      await Promise.resolve();
      check(!visible(), "reset follow-up");
    }
    return "Topcoat and Dioxus passed";
  } finally { host.remove(); }
})();
