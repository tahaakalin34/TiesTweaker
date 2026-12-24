/* The language of the app. The code is written in Turkish; T looks a text up in the chosen language file (lang/*.json) and gives the Turkish one
   when it is missing there. T`{game} opened` and T('plain text') both work, and a translation may move the {0} {1} parts around.
   {0|game|games} picks the first word for one and the second for more. "text§note" tells two meanings of the same Turkish word apart. */
window.LANG = (function () {
  let now = { code: 'tr', texts: {} };
  try { const x = new XMLHttpRequest(); x.open('GET', 'http://lang.localhost/', false); x.send(); now = JSON.parse(x.responseText); } catch (e) {}
  now.locale = { tr: 'tr-TR', en: 'en-GB', de: 'de-DE', es: 'es-ES', it: 'it-IT', fr: 'fr-FR' }[now.code] || now.code;
  now.missing = new Set();
  /** A name that is only sometimes a word of ours, like where a game came from. */
  now.of = s => now.texts[s] || s;
  /** In the middle of a sentence. German keeps its capitals. */
  now.low = s => now.code === 'de' ? s : s.toLocaleLowerCase(now.code);
  document.documentElement.lang = now.code;
  return now;
})();
window.T = function (s, ...v) {
  const text = Array.isArray(s) ? s.map((x, i) => x + (i < v.length ? `{${i}}` : '')).join('') : s;
  let t = LANG.texts[text];
  if (t === undefined) { if (LANG.code !== 'tr') LANG.missing.add(text); t = text.replace(/§.*$/, ''); }
  return t.replace(/\{(\d+)(?:\|([^|}]*)\|([^}]*))?\}/g, (all, i, one, many) => !(i in v) ? all : one === undefined ? v[i] : String(v[i]) === '1' ? one : many);
};
// The few words that are written by CSS.
for (const [name, word] of [['idle', T('BOŞTA')], ['busy', T('DEVREDE')], ['add', T('Ekle')], ['added', T('Eklendi')]]) document.documentElement.style.setProperty(`--w-${name}`, JSON.stringify(word));
/** Translates what the page itself says, before it is painted. */
LANG.page = root => {
  if (LANG.texts[document.title]) document.title = T(document.title);
  const walk = document.createTreeWalker(root, NodeFilter.SHOW_TEXT);
  for (let n; (n = walk.nextNode());) { const t = n.data.trim(); if (t && !/^(SCRIPT|STYLE)$/.test(n.parentNode.nodeName) && LANG.texts[t]) n.data = n.data.replace(t, () => T(t)); }
  for (const a of ['aria-label', 'title', 'placeholder']) root.querySelectorAll(`[${a}]`).forEach(e => { const t = e.getAttribute(a); if (LANG.texts[t]) e.setAttribute(a, T(t)); });
};
