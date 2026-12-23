/* Console mode's opening. Basic: the frame ruler stands up across the screen, then eight of its lines pull together into the bow tie.
   Arcade: the theme's own pixel mark drops in row by row above a filling block bar. Any key skips it. */
(function () {
  const { $ } = AL, ease = t => t < 0 ? 0 : t > 1 ? 1 : 1 - (1 - t) ** 3, inOut = t => t < 0 ? 0 : t > 1 ? 1 : t < .5 ? 4 * t ** 3 : 1 - (-2 * t + 2) ** 3 / 2;
  function ruler(box, done) {
    const c = document.createElement('canvas'), g = c.getContext('2d'), k = devicePixelRatio || 1, W = c.width = innerWidth * k, H = c.height = innerHeight * k; box.append(c);
    const css = getComputedStyle(document.documentElement), white = css.getPropertyValue('--text').trim(), knot = '#4C82FF', off = css.getPropertyValue('--off').trim();
    const step = Math.max(8, Math.round(W / 150)), n = Math.floor(W / step) | 1, mid = (n - 1) / 2, u = H / 32 / 5; // u: one unit of the mark's 32-grid
    // The mark: x of the left edge, width, half height at the left and right edge.
    const h = x => 4 + 6.4 * Math.pow((12.6 - x) / 10.6, 1.25), parts = [];
    for (let i = 0; i < 4; i++) { const a = 2 + 2.9 * i, b = a + 1.9; parts.push([a, 1.9, h(a), h(b)], [32 - b, 1.9, h(b), h(a)]); }
    parts.push([13.9, 4.2, 5.2, 5.2]);
    const picked = new Map(); parts.forEach((p, i) => picked.set(i === 8 ? mid : mid + Math.round((p[0] + p[1] / 2 - 16) * n / 40), p));
    const start = performance.now();
    (function frame(now) {
      const t = (now - start) / 1000; g.clearRect(0, 0, W, H);
      const pull = inOut((t - .75) / .75), gone = ease((t - .7) / .4);
      for (let i = 0; i < n; i++) {
        const x = W / 2 + (i - mid) * step, far = Math.abs(i - mid) / mid, up = ease((t - far * .42) / .4), p = picked.get(i), tall = (i - mid) % 10 === 0 ? .085 : .05;
        const hh = H * tall * up * (1 + .5 * Math.max(0, 1 - Math.abs(t - .25 - far * .4) * 5)), w = Math.max(2, 2 * k);
        if (!p) { if (gone < 1) { g.globalAlpha = 1 - gone; g.fillStyle = off; g.fillRect(x + (W / 2 - x) * .25 * gone, H / 2 - hh, w, hh * 2); } continue; }
        g.globalAlpha = 1; g.fillStyle = i === mid ? knot : white;
        const X = W / 2 + (p[0] - 16) * u, L = x + (X - x) * pull, ww = w + (p[1] * u - w) * pull, l = hh + (p[2] * u - hh) * pull, r = hh + (p[3] * u - hh) * pull;
        g.beginPath(); g.moveTo(L, H / 2 - l); g.lineTo(L + ww, H / 2 - r); g.lineTo(L + ww, H / 2 + r); g.lineTo(L, H / 2 + l); g.fill();
      }
      if (t < 2 && box.isConnected) requestAnimationFrame(frame); else done();
    })(start);
  }
  function pixels(box, theme, done) { box.innerHTML = `<div class="drop">${AL.mark(theme)}</div><b>Ties Tweaker</b><i class="fill"></i>`; setTimeout(done, 2100); }
  AL.intro = () => new Promise(res => {
    const box = $('#boot'), theme = document.documentElement.dataset.theme; let over = false;
    const done = () => { if (over) return; over = true; removeEventListener('keydown', skip, true); removeEventListener('pointerdown', skip, true); document.body.classList.remove('booting'); box.classList.add('gone'); setTimeout(() => box.replaceChildren(), 500); res(); };
    const skip = e => { e.preventDefault(); e.stopPropagation(); done(); };
    AL.skipIntro = done;
    if (AL.reduce) return done();
    addEventListener('keydown', skip, true); addEventListener('pointerdown', skip, true);
    AL.sound('open');
    theme === 'modern' ? ruler(box, done) : pixels(box, theme, done);
  });
})();
