// Run from the repository root with the gallery listening on localhost.
import { $ } from "bun";
const session = (await $`agent-browser session id --scope worktree --prefix genui-visual`.text()).trim();
const browser = (...args) => $`agent-browser --session ${session} ${args}`.quiet();
const update = Bun.argv.includes("--update");
try {
  await browser("open", "http://127.0.0.1:3101/");
  await browser("wait", "#card [data-genui]");
  const result = await browser("eval", await Bun.file("gallery/tests/cards.js").text()).text();
  if (!result.includes("Topcoat and Dioxus passed")) throw Error(result);
  for (const width of [360, 640]) {
    const file = `gallery/tests/cards-${width}.png`;
    await browser("set", "viewport", width, width === 360 ? 960 : 1120);
    for (const dioxus of [false, true]) {
      await browser("eval", `(async () => {
        const {enhance} = await import("/genui.js");
        const examples = await (await fetch("/examples.json")).json();
        const host = document.createElement("main");
        document.body.replaceChildren(host);
        document.body.style = "background:white;margin:0;font:16px Arial;color-scheme:light";
        const root = host.attachShadow({mode:"open"});
        const css = document.createElement("style");
        css.textContent = await (await fetch("/genui.css")).text();
        root.append(css);
        for (const name of ["list","table","line","decision"]) {
          const response = await fetch("/preview?dioxus=${dioxus}", {method:"POST",body:JSON.stringify(examples[name])});
          if (!response.ok) throw Error(name);
          const box = document.createElement("div");
          box.style = "padding:12px 16px";
          box.innerHTML = await response.text();
          root.append(box);
        }
        enhance(root);
        await document.fonts.ready;
        window.scrollTo(0,0);
        if (host.scrollHeight > innerHeight || host.scrollWidth > innerWidth) throw Error("Clipped baseline");
      })()`);
      if (update && !dioxus) await browser("screenshot", file);
      const {data} = await browser("--json", "diff", "screenshot", "--baseline", file).json();
      console.log(width, dioxus ? "Dioxus" : "Topcoat", data.differentPixels, "pixels changed");
      if (data.dimensionMismatch || data.mismatchPercentage > 0.1) throw Error(data.diffPath);
    }
  }
} finally {
  await browser("close");
}
