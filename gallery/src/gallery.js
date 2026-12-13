import { enhance } from "/genui.js";

const $ = id => document.getElementById(id);
const editor = $('editor');
const card = $('card');
const streamButton = $('stream');
let activeStream;
let renderer = 'topcoat';
const endpoint = path => path + '?dioxus=' + (renderer === 'dioxus');
for (const name of ['topcoat', 'dioxus']) {
  $(name).onclick = () => {
    if (name === renderer) return;
    $(renderer).setAttribute('aria-pressed', false);
    renderer = name;
    renderPins();
    $(name).setAttribute('aria-pressed', true);
    update();
  };
}
const tabs = document.querySelectorAll('[data-card]');
const drafts = {};
const formats = document.querySelectorAll('[data-format]');
let layoutFormat = 'compact';
const interactive = ['buttons', 'survey', 'vault'];
const isCompact = () => current === 'compact' || interactive.includes(current);
let examples, current, timer, copyTimer, revision = 0;

function status(message, error = false) {
  $('status').textContent = message;
  $('status').classList.toggle('error', error);
  editor.setAttribute('aria-invalid', error);
}

// Keep the native textarea for caret handling, undo, paste and accessibility.
function highlight() {
  const code = editor.value;
  $('lines').textContent = code.split('\n').map((_, i) => i + 1).join('\n');
  const syntax = $('syntax');
  syntax.replaceChildren();
  let end = 0;
  const tokens = isCompact()
    ? /"(?:\\.|[^"\\\n])*"|\b(?:Card|Row|Grid|Stack|Auto|Orders|Table|Bar|Line|Figures|Compare|from|pick|Date|Range|Multi|Form|Text|Secret|Button|reply|connect_github)\b|\d+/g
    : /"(?:\\.|[^"\\\n])*"|[-\d][\d.eE+-]*|true|false|null/g;
  for (const token of code.matchAll(tokens)) {
    const span = document.createElement('span');
    span.textContent = token[0];
    syntax.append(code.slice(end, token.index), span);
    end = token.index + token[0].length;
    if (isCompact() && /^[a-z]/i.test(token[0])) span.className = 'key';
    else span.className = token[0][0] !== '"' ? 'number' : /^\s*:/.test(code.slice(end)) ? 'key' : 'string';
  }
  syntax.append(code.slice(end) + '\n');
  editor.onscroll();
}

editor.onscroll = () => {
  $('syntax').scrollLeft = editor.scrollLeft;
  $('syntax').scrollTop = $('lines').scrollTop = editor.scrollTop;
};

// The layout drafts share one data document. Editing data previews the last layout.
function previewBody() {
  if (interactive.includes(current)) return JSON.stringify({[current]: editor.value});
  if ($('formats').hidden) return editor.value;
  const read = name => {
    try {
      return drafts[name] === undefined ? examples[name] : JSON.parse(drafts[name]);
    } catch (error) {
      throw new Error((name === 'data' ? 'Data' : 'JSON layout') + ': ' + error.message);
    }
  };
  const data = read('data');
  return layoutFormat === 'compact'
    ? JSON.stringify({compact: {layout: drafts.compact ?? examples.compact, data}})
    : JSON.stringify({composition: {layout: read('json'), data}});
}

function update(delay = 0) {
  activeStream?.abort();
  activeStream = null;
  $('pin').hidden = true;
  streamButton.hidden = true;
  streamButton.classList.remove('running');
  $('run-state').textContent = '';
  highlight();
  const id = ++revision;
  clearTimeout(timer);
  $('submitted').hidden = true;
  $('payload').open = false;
  $('result').textContent = '';
  card.inert = true;
  status('Rendering…');
  timer = setTimeout(async () => {
    try {
      const response = await fetch(endpoint('/preview'), {method: 'POST', body: previewBody()});
      const text = await response.text();
      if (id !== revision) return;
      if (!response.ok) throw new Error(text);
      card.innerHTML = text;
      enhance(card);
      card.inert = false;
      if (!$('formats').hidden) {
        if (current === 'compact') {
          $('pin').hidden = false;
          streamButton.hidden = false;
          streamButton.querySelector('span').textContent = 'Stream';
        }
        status(current === 'data'
          ? 'Shared data for both layouts. Previewing ' + (layoutFormat === 'compact' ? 'Compact.' : 'JSON.')
          : current === 'compact' ? 'Stream reveals each view as its fields become clear. Edit Data to change the values.'
          : 'Compact and JSON are separate drafts. Edit Data to change both previews.');
        return;
      }
      const {progress, view, live} = JSON.parse(previewBody());
      if (live) {
        streamButton.hidden = false;
        streamButton.querySelector('span').textContent = 'Play data';
        status('Each snapshot refreshes the same layout without a model call.');
        return;
      }
      if (current === 'vault') {
        status('Host template preview. Never paste credentials here. Only connect_github is enabled.');
        return;
      }
      if (progress || ['line', 'bar', 'table'].includes(view?.show?.kind)) {
        streamButton.hidden = false;
        streamButton.querySelector('span').textContent = progress ? 'Start' : 'Stream';
        status(progress ? 'Each step advances the progress bar.' : 'The stream adds one row at a time.');
        return;
      }
      status(card.querySelector('input') ? 'Submit to preview the structured reply. Nothing is saved.' :
        card.querySelector('button') ? 'Choose a reply to simulate a chat message.' :
        card.querySelector('a') ? 'Preview only. No account will be connected.' : 'Valid JSON');
    } catch (error) {
      if (id !== revision) return;
      card.textContent = 'Fix the input to preview this card.';
      status(error.message, true);
    }
  }, delay);
}

// A response chunk can contain part of a line or several complete frames.
async function* frames(response) {
  let pending = '';
  for await (const chunk of response.body.pipeThrough(new TextDecoderStream())) {
    const lines = (pending + chunk).split('\n');
    pending = lines.pop();
    for (const line of lines) yield JSON.parse(line);
  }
}

streamButton.onclick = async () => {
  if (activeStream) {
    activeStream.abort();
    return;
  }
  const controller = activeStream = new AbortController();
  const label = streamButton.querySelector('span');
  const state = $('run-state');
  label.textContent = 'Stop';
  streamButton.classList.add('running');
  state.textContent = 'Starting…';
  let count = '';
  try {
    const response = await fetch(endpoint('/stream'), {
      method: 'POST', body: previewBody(), signal: controller.signal,
    });
    if (!response.ok) throw new Error(await response.text());
    for await (const frame of frames(response)) {
      if (activeStream !== controller || controller.signal.aborted) return;
      if (frame.error) throw new Error(frame.error);
      card.innerHTML = frame.html;
      enhance(card);
      const {done, total} = frame.progress;
      count = card.querySelector('progress') ? '' : ' · ' + done + ' / ' + total;
      if (done === total) {
        state.textContent = 'Complete' + count;
        return;
      }
      state.textContent = 'Streaming' + count;
    }
    throw new Error('Stream ended early. Replay to retry.');
  } catch (error) {
    if (activeStream === controller) state.textContent = error.message;
  } finally {
    if (activeStream === controller) {
      if (controller.signal.aborted) state.textContent = 'Stopped' + count;
      activeStream = null;
      streamButton.classList.remove('running');
      label.textContent = 'Replay';
    }
  }
};

function select(name) {
  current = name;
  const layout = ['compact', 'json', 'data'].includes(name);
  if (layout && name !== 'data') layoutFormat = name;
  $('formats').hidden = !layout;
  $('editor-title').hidden = layout;
  const label = isCompact() ? 'Compact syntax' : 'JSON input';
  $('editor-title').querySelector('label').textContent = label;
  editor.setAttribute('aria-label', {compact: 'Compact layout', json: 'JSON layout', data: 'Shared data'}[name] ?? label);
  for (const button of formats) button.setAttribute('aria-pressed', button.dataset.format === name);
  for (const tab of tabs) tab.setAttribute('aria-pressed', tab.dataset.card === (layout ? 'composition' : name));
  // Keep short rows and column lists on one line.
  editor.value = drafts[name] ?? (interactive.includes(name) ? examples[name][name] : name === 'compact' ? examples.compact : JSON.stringify(examples[name], null, 2)
    .replace(/\{[^{}\[\]]*\}|\[[^{}\[\]]*\]/g,
      row => {
        const inline = row.replace(/\n +/g, ' ');
        return inline.length <= 52 ? inline : row;
      }));
  editor.scrollTop = editor.scrollLeft = 0;
  update();
}

editor.oninput = () => {
  drafts[current] = editor.value;
  update(180);
};
$('reset').onclick = () => {
  delete drafts[current];
  select(current);
};
$('copy').onclick = async () => {
  try {
    await navigator.clipboard.writeText(editor.value);
    const label = $('copy').querySelector('span');
    label.textContent = 'Copied';
    clearTimeout(copyTimer);
    copyTimer = setTimeout(() => label.textContent = 'Copy', 1500);
  } catch {
    editor.select();
    status('Input selected. Use your keyboard to copy it.');
  }
};
$('theme').onclick = () => {
  const root = document.documentElement;
  const dark = root.dataset.theme === 'light';
  root.dataset.theme = dark ? 'dark' : 'light';
  $('theme').setAttribute('aria-pressed', dark);
};
for (const id of ['wide', 'narrow']) {
  $(id).onclick = () => {
    $('frame').classList.toggle('mobile', id === 'narrow');
    $('wide').setAttribute('aria-pressed', id === 'wide');
    $('narrow').setAttribute('aria-pressed', id === 'narrow');
  };
}

$('again').onclick = () => update();
card.oninput = () => { $('result').textContent = ''; };
card.onsubmit = async event => {
  event.preventDefault();
  if (event.submitter?.name === 'text') {
    $('result').textContent = event.submitter.value;
    return;
  }
  const id = ++revision;
  const pairs = [...new FormData(card)];
  card.inert = true;
  try {
    const response = await fetch(endpoint('/submit'), {
      method: 'POST',
      headers: {'Content-Type': 'application/json'},
      body: JSON.stringify({form: current === 'survey' ? editor.value : JSON.parse(editor.value).form, pairs}),
    });
    const text = await response.text();
    if (revision !== id) return;
    if (!response.ok) throw new Error(text);
    const {html, answers} = JSON.parse(text);
    card.innerHTML = html;
    $('result').textContent = '';
    $('answers').textContent = JSON.stringify(answers, null, 2);
    $('submitted').hidden = false;
    status('Reply validated locally. Nothing was saved.');
  } catch (error) {
    if (revision === id) $('result').textContent = error.message;
  } finally {
    if (revision === id) card.inert = false;
  }
};
card.onclick = event => {
  if (event.target.closest('[data-genui-vault]')) {
    $('result').textContent = 'Demo only. The app opens its own vault to finish connecting.';
    return;
  }
  if (!event.target.closest('a')) return;
  event.preventDefault();
  $('result').textContent = 'In chat, this opens Connections to finish setup.';
};

// This demo has one authorized source. Save definitions, never result rows.
const key = "genui.store.pins.v1";
let pins = [];
try {
  const saved = JSON.parse(localStorage.getItem(key));
  if (Array.isArray(saved)) pins = saved.filter(pin => pin?.source === "store" && typeof pin.layout === "string").slice(0, 6);
} catch { /* Storage can be disabled. Previews still work. */ }

function savePins(next) {
  try {
    localStorage.setItem(key, JSON.stringify(next));
    pins = next;
    renderPins();
    return true;
  } catch {
    status("Allow browser storage to save layouts.", true);
    return false;
  }
}

$('pin').onclick = () => {
  if (pins.some(pin => pin.layout === editor.value)) return status("Already pinned.");
  if (pins.length === 6) return status("Remove a pin first. This demo holds six.", true);
  if (savePins([...pins, {source: "store", layout: editor.value}])) {
    $('dashboard').scrollIntoView({block: "start"});
  }
};
$('refresh').onclick = renderPins;
function renderPins() {
  $('dashboard').hidden = !pins.length;
  $('pins').replaceChildren();
  for (const pin of pins) {
    const item = document.createElement('article');
    const body = document.createElement('div');
    body.textContent = "Refreshing…";
    const remove = document.createElement('button');
    remove.className = 'tool';
    remove.textContent = "Unpin";
    remove.onclick = () => savePins(pins.filter(other => other !== pin));
    item.append(body, remove);
    $('pins').append(item);
    refreshPin(pin, body);
  }
}

async function refreshPin(pin, body) {
  try {
    const data = drafts.data === undefined ? examples.data : JSON.parse(drafts.data);
    const response = await fetch(endpoint('/preview'), {method: 'POST', body: JSON.stringify({pinned: {pin, data}})});
    if (!response.ok) throw Error(await response.text());
    body.innerHTML = await response.text();
    enhance(body);
  } catch (error) {
    body.textContent = 'Could not refresh. ' + error.message;
  }
}

async function start() {
  examples = await (await fetch('/examples.json')).json();
  examples.json = examples.composition.composition.layout;
  examples.data = examples.composition.composition.data;
  for (const button of formats) button.onclick = () => select(button.dataset.format);
  for (const tab of tabs) tab.onclick = () => {
    tab.scrollIntoView({block: 'nearest', inline: 'nearest'});
    select(tab.dataset.card === 'composition' ? layoutFormat : tab.dataset.card);
  };
  renderPins();
  const target = location.hash.slice(1);
  const preset = Array.from(tabs).find(tab => tab.dataset.card === target);
  select(preset && target !== 'composition' ? target : 'compact');
  preset?.scrollIntoView({block: 'nearest', inline: 'nearest'});
}
start().catch(() => status('Could not load examples. Reload the page to retry.', true));
