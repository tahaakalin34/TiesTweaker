/* The mark: a bow tie (Ties) made of ruler lines, its knot the lit needle. Basic keeps the official colours whatever the accent is;
   each arcade theme gets a pixel version in its own colours. The same drawing goes to the taskbar and the tray.
   app/icons/make_icon.py draws the Basic one for the exe: keep the two in step. */
(function () {
  const OFFICIAL = { knot: '#4C82FF', tile: '#050608', line: '#FFFFFF' };
  // tile, edge, wing, light on the wing, knot
  const ARCADE = {
    sepia: ['#F4EAD5', '#2B1E14', '#B5542D', '#E39A6C', '#2F5E5C'], light: ['#FFFFFF', '#1D1A17', '#1D1A17', '#77706A', '#E4572E'],
    dark: ['#08090B', '#CFC9BC', '#E6E2D8', '#FFFFFF', '#8FA4F5'], larp: ['#240A0F', '#8C6E3C', '#9C2436', '#D4566A', '#D6B06A'], witch: ['#24123F', '#B9A0F5', '#8D5CF0', '#C9B2FF', '#FFD84D']
  };
  const colors = theme => { const o = LOOK.on.style === 'own' && LOOK.on.own; return o ? [o.card, o.line, o.accent, OWN.mix(o.accent, '#FFFFFF', .4), o.accent2] : ARCADE[theme]; };
  const TIE = ['TT............TT', 'THTT........TTTT', 'THTTTT.KK.TTTTTT', 'THTTTTTKKTTTTTTT', 'THTTTTTKKTTTTTTT', 'THTTTT.KK.TTTTTT', 'THTT........TTTT', 'TT............TT'];
  /** Slanted lines following a gentle curve towards the knot: four a side, three where it is drawn small. */
  function lines(color, small) {
    const [count, step, width] = small ? [3, 3.8, 2.3] : [4, 2.9, 1.9];
    const h = x => 4 + 6.4 * Math.pow((12.6 - x) / 10.6, 1.25), f = v => v.toFixed(2);
    let d = '';
    for (let i = 0; i < count; i++) { const a = 2 + step * i, b = a + width; for (const m of [x => x, x => 32 - x]) d += `M${f(m(a))} ${f(16 - h(a))}L${f(m(b))} ${f(16 - h(b))}V${f(16 + h(b))}L${f(m(a))} ${f(16 + h(a))}z`; }
    return `<path fill="${color}" d="${d}"/><path fill="${OFFICIAL.knot}" d="M13.900 10.800h4.200v10.400h-4.200z"/>`;
  }
  function pixels(theme) {
    const [, , T, H, K] = colors(theme), tie = { map: TIE, pal: { T, H, K }, sh: 'none' };
    if (theme !== 'witch') return AL.pixelSVG(tie);
    const hat = AL.ICONS.witch; // the wizard: a hat, and the tie under it
    return AL.pixelSVG({ map: [...hat.map, '.'.repeat(18), ...TIE.map(r => '.' + r + '.')], pal: { ...hat.pal, ...tie.pal }, sh: 'none' });
  }
  AL.mark = theme => theme === 'modern' ? `<svg viewBox="1 4 30 24">${lines('currentColor', true)}</svg>` : pixels(theme);
  const tile = theme => {
    const head = '<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 32 32" width="64" height="64">';
    if (theme === 'modern') return `${head}<rect width="32" height="32" rx="7" fill="${OFFICIAL.tile}"/><g transform="translate(2.900 2.900) scale(.82)">${lines(OFFICIAL.line)}</g></svg>`;
    const [bg, edge] = colors(theme);
    return `${head}<path fill="${edge}" d="M2 0h28v2h2v28h-2v2H2v-2H0V2h2z"/><path fill="${bg}" d="M2 2h28v28H2z"/>${pixels(theme).replace('<svg ', '<svg x="4" y="4" width="24" height="24" ')}</svg>`;
  };
  let shown = '';
  /** Menu mark now, taskbar and tray right after. */
  AL.showMark = async () => {
    const theme = document.documentElement.dataset.theme;
    const key = theme + (theme !== 'modern' && LOOK.on.style === 'own' ? colors(theme).join() : '');
    if (key === shown) return;
    shown = key; AL.$$('.mark').forEach(m => m.innerHTML = AL.mark(theme));
    if (!document.body.classList.contains('framed')) return; // the taskbar icon is the main window's job
    try {
      const i = new Image(); i.src = 'data:image/svg+xml,' + encodeURIComponent(tile(theme)); await i.decode();
      const c = document.createElement('canvas'); c.width = c.height = 64; const g = c.getContext('2d'); g.drawImage(i, 0, 0, 64, 64);
      if (key === shown) await AL.invoke('set_icon', { rgba: [...g.getImageData(0, 0, 64, 64).data] });
    } catch (e) {} // the exe keeps its own icon
  };
})();
