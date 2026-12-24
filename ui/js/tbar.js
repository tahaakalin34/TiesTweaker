/* The title bar: window buttons, the running game, the mini player and the way into console mode. */
(function () {
  const { $, $$ } = AL, win = window.__TAURI__.window.getCurrentWindow();
  $$('[data-win]').forEach(b => b.addEventListener('click', () => win[b.dataset.win]()));
  const max = $('[data-win=toggleMaximize]');
  const state = async () => { const on = await win.isMaximized(); max.classList.toggle('is-max', on); max.setAttribute('aria-label', on ? T('Önceki boyut') : T('Büyüt')); };
  win.onResized(state); state();
  win.onFocusChanged(({ payload }) => document.documentElement.classList.toggle('blurred', !payload));

  const live = name => { $('#tbLive').textContent = name ? T`${name} açık` : ''; };
  AL.invoke('pulse').then(p => live(p.game)).catch(() => {});
  AL.on('live', e => { live(e.on ? e.name : ''); if (e.notes.length) AL.toast(`${e.name}: ${e.notes.join('. ')}`); });


  AL.enterConsole = async e => {
    const c = document.createElement('div'); c.className = 'curtain';
    c.style.setProperty('--x', (e && e.clientX || innerWidth / 2) + 'px'); c.style.setProperty('--y', (e && e.clientY || innerHeight / 2) + 'px');
    document.body.append(c); AL.sound('open');
    await new Promise(r => setTimeout(r, AL.reduce ? 0 : 560));
    try { await AL.invoke('console_open'); } catch (x) { AL.toast(String(x)); }
    setTimeout(() => c.remove(), 1500);
  };
  // Console mode can send people to a page here.
  addEventListener('storage', e => { if (e.key === 'ties-goto' && e.newValue) location.hash = '#' + JSON.parse(e.newValue).split('|')[0]; });
  $('#tbConsole').addEventListener('click', AL.enterConsole);
})();
