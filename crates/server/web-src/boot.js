// 画面（WebAssembly）を起こす。lightboard.js と lightboard_bg.wasm は、画面の crate を build した物（ci/build-web.sh）。
// 起こす前に、画面の言語を決めて <html lang> に書く（画面は、起きた時に <html lang> を読む）: cookie callboard-lang →
// ブラウザの言語の並びの初めの 1 つ → 日本語。server が上流に頼む言語の決め方（crates/server/src/lang.rs）と同じ。
// 読み込んでいる間は「読み込み中」を、起こせなければ訳を出し、body の data-state に印を付ける。
// lightboard.js は、try の中で読む（頭で import すると、取れない時に、この script が 1 行も動かない）。

const TEXT = {
  ja: { loading: '読み込み中…', failed: '画面を起こせません' },
  en: { loading: 'Loading…', failed: 'Cannot start the screen' },
};

/** 言語の名（en-US など）を ja か en に寄せる。どちらでもなければ null。 */
function normalize(name) {
  const base = (name ?? '').split('-')[0].toLowerCase();
  return Object.hasOwn(TEXT, base) ? base : null;
}

function chooseLang() {
  const cookie = document.cookie
    .split(';')
    .map((part) => part.trim().split('='))
    .find(([name]) => name === 'callboard-lang');
  return normalize(cookie?.[1]) ?? normalize(navigator.languages?.[0] ?? navigator.language) ?? 'ja';
}

const lang = chooseLang();
document.documentElement.lang = lang;

const canvas = document.getElementById('screen');
const message = document.getElementById('message');
message.textContent = TEXT[lang].loading;
try {
  const { default: init, WebHandle } = await import('/static/lightboard.js');
  await init();
  await new WebHandle().start(canvas);
  message.hidden = true;
  document.body.dataset.state = 'started';
  canvas.focus();
} catch (error) {
  console.error(error);
  canvas.hidden = true;
  message.textContent = `${TEXT[lang].failed}: ${error?.message ?? error}`;
  document.body.dataset.state = 'error';
}
