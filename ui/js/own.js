/* A theme somebody made: six colours and a few choices from fixed lists. Nothing in it is ever used as CSS or HTML as it came,
   so a theme from a stranger can only change colours. Loaded by boot.js users right after it, before the first paint. */
(function () {
  const HEX = /^#[0-9a-f]{6}$/i, COLORS = ['bg', 'card', 'text', 'line', 'accent', 'accent2'];
  const LISTS = { base: ['flat', 'retro'], pattern: ['none', 'dots', 'grid', 'lines', 'slant', 'stars'], sound: ['modern', 'sepia', 'light', 'dark', 'larp', 'witch'] };
  const rgb = h => [1, 3, 5].map(i => parseInt(h.slice(i, i + 2), 16)), hex = a => '#' + a.map(v => Math.round(v).toString(16).padStart(2, '0')).join('').toUpperCase();
  const lum = h => { const [r, g, b] = rgb(h).map(v => (v /= 255) <= .04045 ? v / 12.92 : ((v + .055) / 1.055) ** 2.4); return .2126 * r + .7152 * g + .0722 * b; };
  const ratio = (a, b) => { const [x, y] = [lum(a), lum(b)].sort((p, q) => q - p); return (x + .05) / (y + .05); };
  const mix = (a, b, p) => { const y = rgb(b); return hex(rgb(a).map((v, i) => v + (y[i] - v) * p)); };
  /** The same colour, only as much lighter or darker as it takes to be read on all of `on`. */
  function legible(c, on, goal) {
    const worst = x => Math.min(...on.map(o => ratio(x, o))), end = worst('#FFFFFF') > worst('#000000') ? '#FFFFFF' : '#000000';
    for (let p = 0; p <= 1.001; p += .05) { const x = mix(c, end, Math.min(1, p)); if (worst(x) >= goal) return x; }
    return end;
  }
  /** Rebuilds a theme from only what is allowed; null when it is not one. */
  function clean(raw) {
    if (!raw || typeof raw !== 'object' || raw.v !== 1 || COLORS.some(k => typeof raw[k] !== 'string' || !HEX.test(raw[k]))) return null;
    const t = { v: 1, name: String(raw.name || '').normalize('NFC').replace(/[\p{C}<>]/gu, '').replace(/\s+/g, ' ').trim().slice(0, 24) || T('Adsız tema') };
    COLORS.forEach(k => { t[k] = raw[k].toUpperCase(); });
    for (const k in LISTS) t[k] = LISTS[k].includes(raw[k]) ? raw[k] : LISTS[k][0];
    t.radius = Number.isFinite(raw.radius) ? Math.max(0, Math.min(20, Math.round(raw.radius))) : 8;
    t.icon = typeof raw.icon === 'string' && /^[.1-4]{256}$/.test(raw.icon) ? raw.icon : '.'.repeat(256);
    return t;
  }
  /** Everything the style sheets need, worked out from the six colours. */
  function vars(t) {
    const dark = lum(t.bg) < .2, flat = t.base === 'flat', on = [t.bg, t.card], text = legible(t.text, on, 4.5);
    const v = { '--bg': t.bg, '--card': t.card, '--field': dark ? mix(t.card, text, .07) : mix(t.card, '#FFFFFF', .55), '--line': t.line, '--text': text,
      '--soft': legible(mix(text, t.bg, .2), on, 4.5), '--muted': legible(mix(text, t.bg, .42), on, 4.5), '--dash': mix(t.line, t.bg, .62),
      '--accent': t.accent, '--on-accent': ratio(t.accent, '#FFFFFF') >= ratio(t.accent, '#000000') ? '#FFFFFF' : '#000000', '--link': legible(flat ? t.accent : t.accent2, on, 4.5), '--glow': t.accent,
      '--dot': 'transparent', '--sh': flat ? 'transparent' : dark ? mix(t.bg, t.line, .3) : mix(t.line, '#000000', .15), '--sh-soft': flat ? 'transparent' : dark ? 'rgba(0,0,0,.45)' : 'rgba(0,0,0,.16)', '--pat': mix(t.bg, text, dark ? .11 : .08) };
    [['--ok', dark ? '#6FE3A5' : '#0B7040'], ['--warn', dark ? '#FFCE6B' : '#7E5000'], ['--bad', dark ? '#FF6B70' : '#C3182B']].forEach(([k, c]) => { v[k] = legible(c, on, 4.5); });
    if (flat) Object.assign(v, { '--a1': t.accent, '--a2': t.accent2, '--off': mix(t.bg, text, .2) });
    return { dark, v };
  }
  const NAMES = ['--bg', '--card', '--field', '--line', '--text', '--soft', '--muted', '--dash', '--accent', '--link', '--glow', '--dot', '--sh', '--sh-soft', '--pat', '--ok', '--warn', '--bad', '--off'];
  window.OWN = { COLORS, LISTS, clean, vars, mix, ratio, legible, lum, NAMES,
    put(t, root) { const { dark, v } = vars(t); for (const k in v) root.style.setProperty(k, v[k]); root.style.colorScheme = dark ? 'dark' : 'light'; root.dataset.own = '1'; root.dataset.pattern = t.pattern; return dark; },
    off(root) { NAMES.forEach(k => root.style.removeProperty(k)); root.style.colorScheme = ''; delete root.dataset.own; delete root.dataset.pattern; } };
})();
