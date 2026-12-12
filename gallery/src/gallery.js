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
    $(name).setAttribute('aria-pressed', true);
    update();
  };
}
const tabs = document.querySelectorAll('[data-card]');
const drafts = {};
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
  for (const token of code.matchAll(/"(?:\\.|[^"\\\n])*"|[-\d][\d.eE+-]*|true|false|null/g)) {
    const span = document.createElement('span');
    span.textContent = token[0];
    syntax.append(code.slice(end, token.index), span);
    end = token.index + token[0].length;
    span.className = token[0][0] !== '"' ? 'number' : /^\s*:/.test(code.slice(end)) ? 'key' : 'string';
  }
  syntax.append(code.slice(end) + '\n');
  editor.onscroll();
}

editor.onscroll = () => {
  $('syntax').scrollLeft = editor.scrollLeft;
  $('syntax').scrollTop = $('lines').scrollTop = editor.scrollTop;
};

function update(delay = 0) {
  activeStream?.abort();
  activeStream = null;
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
      const response = await fetch(endpoint('/preview'), {method: 'POST', body: editor.value});
      const text = await response.text();
      if (id !== revision) return;
      if (!response.ok) throw new Error(text);
      card.innerHTML = text;
      card.inert = false;
      const {progress, view} = JSON.parse(editor.value);
      if (progress || ['line', 'bar', 'table'].includes(view?.show?.kind)) {
        streamButton.hidden = false;
        streamButton.querySelector('span').textContent = progress ? 'Start' : 'Stream';
        status(progress ? 'Each step advances the progress bar.' : 'The stream adds one row at a time.');
        return;
      }
      for (const range of card.querySelectorAll('input[type="range"]')) {
        const output = range.closest('[data-genui-field]').querySelector('output');
        output.hidden = false;
        range.oninput = () => output.value = range.value;
        range.oninput();
      }
      status(card.querySelector('input') ? 'Submit to preview the structured reply. Nothing is saved.' :
        card.querySelector('button') ? 'Choose a reply to simulate a chat message.' :
        card.querySelector('a') ? 'Preview only. No account will be connected.' : 'Valid JSON');
    } catch (error) {
      if (id !== revision) return;
      card.textContent = 'Fix the JSON to preview this card.';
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
      method: 'POST', body: editor.value, signal: controller.signal,
    });
    if (!response.ok) throw new Error(await response.text());
    for await (const frame of frames(response)) {
      if (activeStream !== controller || controller.signal.aborted) return;
      if (frame.error) throw new Error(frame.error);
      card.innerHTML = frame.html;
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
  for (const tab of tabs) tab.setAttribute('aria-pressed', tab.dataset.card === name);
  // Keep short rows and column lists on one line.
  editor.value = drafts[name] ?? JSON.stringify(examples[name], null, 2)
    .replace(/\{[^{}\[\]]*\}|\[[^{}\[\]]*\]/g,
      row => {
        const inline = row.replace(/\n +/g, ' ');
        return inline.length <= 52 ? inline : row;
      });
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
    status('JSON selected. Use your keyboard to copy it.');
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
      body: JSON.stringify({form: JSON.parse(editor.value).form, pairs}),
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
  if (!event.target.closest('a')) return;
  event.preventDefault();
  $('result').textContent = 'In chat, this opens Connections to finish setup.';
};

async function start() {
  examples = await (await fetch('/examples.json')).json();
  for (const tab of tabs) tab.onclick = () => {
    tab.scrollIntoView({block: 'nearest', inline: 'nearest'});
    select(tab.dataset.card);
  };
  select('line');
}
start().catch(() => status('Could not load examples. Reload the page to retry.', true));
