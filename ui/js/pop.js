/* The bar of the small window over a game. The stream itself is a separate view below it, and covers it while the mouse is elsewhere. */
(function () {
  const { $ } = AL, CORNERS = ['tl', 'tr', 'br', 'bl'], SIZES = [320, 480, 720]; let p = {};
  const next = (all, now) => all[(all.indexOf(now) + 1) % all.length];
  const draw = x => { p = x; if (!x.label) return; $('#face').innerHTML = AL.logo(x.site) || ''; $('#title').textContent = x.title; $('#wait').textContent = x.loading ? T('Açılıyor…') : ''; };
  document.addEventListener('click', e => {
    const b = e.target.closest('[data-a]'); if (!b) return; const a = b.dataset.a;
    AL.invoke('pop_do', { action: a, value: a === 'corner' ? next(CORNERS, p.corner) : a === 'size' ? String(next(SIZES, p.width)) : null }).catch(x => { $('#title').textContent = String(x); });
  });
  AL.on('pop', draw); AL.invoke('pop_state').then(draw);
})();
