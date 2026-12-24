/* Runs before the first paint, so the window never flashes the wrong theme.
   LOOK holds every appearance choice; apply() is the only place that turns it into attributes and variables. */
window.LOOK = (function () {
  const KEY = 'ties-look', root = document.documentElement;
  // name, then [from, to, text on top] for dark and for light
  const ACCENTS = {
    ice: [T('Buz'), ['#CFE6FF', '#2F62FF', '#020A1E'], ['#0B4FD6', '#0A2A80', '#FFFFFF']],
    ocean: [T('Okyanus'), ['#6E9BFF', '#2230D8', '#02061C'], ['#2A3FD0', '#141E7A', '#FFFFFF']],
    glacier: [T('Buzul'), ['#9DF7E5', '#0C8CA0', '#02140F'], ['#0A7568', '#064650', '#FFFFFF']],
    red: [T('Kırmızı'), ['#FF5660', '#8E0A1E', '#160003'], ['#C8142A', '#6E0614', '#FFFFFF']],
    amber: [T('Kehribar'), ['#FFC36A', '#C2490F', '#1C1003'], ['#9C4A06', '#5E2A03', '#FFFFFF']],
    mono: [T('Monokrom'), ['#FFFFFF', '#5C6068', '#000000'], ['#000000', '#7A7F88', '#FFFFFF']]
  };
  const DEFAULTS = { style: 'basic', mode: 'dark', accent: 'ice', custom: '#7C9CFF', arcade: 'sepia', ground: 'black',
    nav: 'side', radius: 3, scale: 100, density: 'normal', effect: 'circle', speed: 'normal', own: null };
  const VALID = { style: ['basic', 'arcade', 'own'], mode: ['dark', 'light'], accent: [...Object.keys(ACCENTS), 'custom'], arcade: ['sepia', 'light', 'dark', 'larp', 'witch'], ground: ['black', 'coal'],
    nav: ['side', 'rail', 'top'], density: ['normal', 'tight'], effect: ['circle', 'fade', 'off'], speed: ['fast', 'normal', 'slow'] };
  function clean(raw) {
    const out = { ...DEFAULTS };
    for (const k in DEFAULTS) {
      if (k === 'own') continue;
      const v = raw && raw[k];
      if (VALID[k] ? VALID[k].includes(v) : k === 'custom' ? /^#[0-9a-f]{6}$/i.test(v) : Number.isFinite(v)) out[k] = v;
    }
    out.radius = Math.max(0, Math.min(20, out.radius)); out.scale = Math.max(85, Math.min(130, out.scale));
    out.own = OWN.clean(raw && raw.own); if (out.style === 'own' && !out.own) out.style = 'basic';
    return out;
  }
  const bright = hex => { const [r, g, b] = [1, 3, 5].map(i => (parseInt(hex.slice(i, i + 2), 16) / 255) ** 2.2); return .2126 * r + .7152 * g + .0722 * b; };
  function colors(l, name = l.accent) {
    if (name === 'custom') return [l.custom, `color-mix(in oklab, ${l.custom} 82%, ${bright(l.custom) > .2 ? '#fff' : '#000'})`, bright(l.custom) > .2 ? '#05070A' : '#FFFFFF'];
    return ACCENTS[name][l.mode === 'dark' ? 1 : 2];
  }
  const me = { ACCENTS, DEFAULTS, colors, clean, now: clean(null) };
  me.apply = l => {
    const own = l.style === 'own' ? l.own : null, basic = l.style === 'basic', d = root.dataset, s = root.style;
    me.on = l; // what is worn right now; the workshop tries themes on without choosing them
    OWN.off(root);
    d.theme = basic || (own && own.base === 'flat') ? 'modern' : own ? 'sepia' : l.arcade;
    d.mode = l.mode; d.ground = l.ground; d.nav = l.nav; d.density = l.density;
    const c = colors(l);
    ['--a1', '--a2', '--on-accent'].forEach((k, i) => basic ? s.setProperty(k, c[i]) : s.removeProperty(k));
    if (own) { d.mode = OWN.put(own, root) ? 'dark' : 'light'; d.ground = 'black'; }
    s.setProperty('--radius', (own ? own.radius : l.radius) + 'px');
    s.setProperty('--zoom', l.scale / 100);
  };
  me.save = patch => { me.now = clean({ ...me.now, ...patch }); try { localStorage.setItem(KEY, JSON.stringify(me.now)); } catch (e) {} };
  try { me.now = clean(JSON.parse(localStorage.getItem(KEY))); } catch (e) {}
  me.apply(me.now);
  // Every window of ours follows the theme chosen in another one.
  addEventListener('storage', e => { if (e.key !== KEY) return; try { me.now = clean(JSON.parse(e.newValue)); me.apply(me.now); dispatchEvent(new Event('look')); } catch (x) {} });
  return me;
})();
// The fonts are part of the app. The main window stays hidden until they are ready (app.js).
window.FONTS = new Promise(r => document.head.append(Object.assign(document.createElement('link'), { rel: 'stylesheet', href: 'css/fonts.css', onload: r, onerror: r })))
  .then(() => Promise.all([...document.fonts].map(f => f.load().catch(() => {}))));
