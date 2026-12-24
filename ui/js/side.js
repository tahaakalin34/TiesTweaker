/* The player at the side of the window. It slides in over the edge, the page beside it stays usable. On top a stage: the cover of what
   plays, or the video itself when it was opened in this app. Below it AL.music with the buttons and one row per place that plays. */
(function () {
  const { $, esc } = AL, root = document.documentElement;
  const VIDEO = ['YouTube', 'Twitch', 'Kick', 'Netflix'], BROWSERS = ['Microsoft Edge', 'Chrome', 'Firefox', 'Brave', 'Opera'];
  const P = { play: 'M7 4.500v15L19.500 12z', win: 'M4 5h16v14H4zM4 9h16', full: 'M4 9V4h5M20 9V4h-5M4 15v5h5M20 15v5h-5', x: 'M6 6l12 12M18 6L6 18', back: 'M14.500 5l-7 7 7 7', page: 'M4 5h16v14H4zM4 10h16M10 10v9', fold: 'M5 15l7-7 7 7', pip: 'M3 5h18v14H3zM12 11.500h6.500V16H12z', pull: 'M4 4v16M20 12H9M13 7l-5 5 5 5' };
  const svg = p => `<svg viewBox="0 0 24 24" aria-hidden="true"><path d="${P[p]}"/></svg>`;
  const el = document.createElement('aside'); el.className = 'drawer'; el.id = 'side'; el.inert = true; el.setAttribute('aria-label', T('Oynatıcı'));
  el.innerHTML = `<div class="grip" role="separator" aria-orientation="vertical" aria-label="${T`Oynatıcının genişliği`}" tabindex="0"></div>
    <div class="side-top"><h2>${T`Oynatıcı`}</h2><button type="button" class="ic" id="sideX" aria-label="${T`Oynatıcıyı kapat`}">${svg('x')}</button></div>
    <i class="glow" aria-hidden="true"></i><div class="side-in"><div class="stage-v" id="stageV"><div class="cover-v" aria-hidden="true"></div><div class="tube" id="tube"><span></span></div></div>
    <div class="side-do" id="sideDo"></div><div class="music" id="sideMusic"></div></div>`;
  $('.framed').append(el);
  const tube = $('#tube'), cover = $('.cover-v', el), stage = $('#stageV'), acts = $('#sideDo');
  let on = false, dock = { label: '' }, song = null, hidden = false, moving = false, art = '';

  // ---------- where the video goes: a separate view that has to be told ----------
  let sent = '';
  function place() {
    const r = tube.getBoundingClientRect(), show = on && dock.label && !hidden && !moving && !$('dialog[open]') && !$('.curtain') && !root.hasAttribute('aria-busy');
    const top = $('.side-in').getBoundingClientRect().top, cut = r.top < top - 1; // scrolled under the bar: a view cannot be clipped
    const v = dock.label && dock.wide ? [0, 0, innerWidth, innerHeight] : show && !cut ? [r.left, r.top, r.width, r.height].map(n => Math.round(n)) : [0, 0, 0, 0], key = dock.label + v;
    if (key !== sent) { sent = key; AL.place(v, false, () => { sent = ''; }); }
  }
  setInterval(place, 150); addEventListener('resize', place); new ResizeObserver(place).observe(tube); $('.side-in').addEventListener('scroll', place);

  // ---------- open, close, width ----------
  const width = () => AL.clamp(AL.store.get('side', 400), 320, Math.max(320, Math.min(900, innerWidth - 60)));
  const size = () => { document.body.style.setProperty('--side-w', width() + 'px'); };
  AL.side = want => {
    if (want === on) return;
    on = want; el.inert = !on; moving = true; place(); size();
    document.body.classList.toggle('with-side', on); $('#tbMusic .tb-btn').setAttribute('aria-expanded', String(on));
    setTimeout(() => { moving = false; place(); }, AL.reduce ? 0 : 300);
    if (!on && spotIn) spotIn.out(); if (on) { AL.invoke('spot_warm').catch(() => {}); player.refresh(); $('#sideX').focus({ preventScroll: true }); } else $('#tbMusic .tb-btn').focus({ preventScroll: true });
  };
  $('#tbMusic .tb-btn').addEventListener('click', () => AL.side(!on)); $('#sideX').addEventListener('click', () => AL.side(false));
  el.addEventListener('keydown', e => { if (e.key === 'Escape') AL.side(false); });
  addEventListener('resize', size); size();
  const grip = $('.grip', el), wide = w => { AL.store.set('side', Math.round(w)); size(); place(); };
  grip.addEventListener('pointerdown', e => {
    grip.setPointerCapture(e.pointerId); moving = true; place(); document.body.classList.add('sizing');
    const move = m => wide(innerWidth - m.clientX);
    grip.addEventListener('pointermove', move);
    grip.addEventListener('lostpointercapture', () => { grip.removeEventListener('pointermove', move); document.body.classList.remove('sizing'); moving = false; place(); }, { once: true });
  });
  grip.addEventListener('keydown', e => { const d = { ArrowLeft: 40, ArrowRight: -40 }[e.key]; if (d) { e.preventDefault(); wide(width() + d); } });

  // ---------- stage ----------
  const own = p => p && p.id.startsWith('tab:') ? p.id.slice(4) : '';
  const here = () => !!dock.label && !hidden, mine = () => dock.label && (own(song) === dock.label || (dock.plain && song && song.id.startsWith('own:')));
  const b = (act, icon, text) => `<button type="button" class="btn btn--sm" data-act="${act}">${svg(icon)}${text}</button>`, small = (act, icon, text) => `<button type="button" class="ic" data-act="${act}" aria-label="${text}" title="${text}">${svg(icon)}</button>`;
  let drawn = '', spotIn;
  function draw() {
    stage.classList.toggle('live', here()); stage.classList.toggle('busy', here() && dock.loading);
    if (spotIn && spotIn.on) return;
    stage.hidden = !here() && !song; $('span', tube).textContent = here() ? T`${dock.site || dock.title} açılıyor` : '';
    const list = [];
    if (here()) {
      if (VIDEO.includes(dock.site) && mine()) list.push(dock.filled ? b('page', 'page', T('Siteyi göster')) : b('fill', 'play', T('Sadece video')));
      if (!dock.filled) list.push(small('back', 'back', T('Geri')));
      list.push(small('full', 'full', T('Tam ekran')), ...(VIDEO.includes(dock.site) ? [small('pip', 'pip', T('Oyunun üstünde küçük pencerede izle'))] : []), small('window', 'win', T('Ayrı pencerede aç')), small('hide', 'fold', T('Videoyu gizle, ses devam etsin')), small('close', 'x', T('Kapat')));
    } else if (dock.label && (!song || mine())) list.push(b('show', 'play', VIDEO.includes(dock.site) ? T('İzle') : T('Siteyi göster')), small('close', 'x', T('Kapat')));
    else if (own(song)) list.push(b('watch', 'play', VIDEO.includes(song.site) ? T('Burada izle') : T('Siteyi göster')), ...(VIDEO.includes(song.site) ? [small('pip', 'pip', T('Oyunun üstünde küçük pencerede izle'))] : []));
    else if (song && !song.last && song.site && (BROWSERS.includes(song.app) || ['YouTube', 'Twitch', 'Kick'].includes(song.site)) && !song.id.startsWith('own:')) list.push(b('pull', 'pull', T('Uygulamaya al')), ...(['YouTube', 'Twitch', 'Kick'].includes(song.site) ? [small('pip', 'pip', T('Oyunun üstünde küçük pencerede izle'))] : []));
    const html = list.join(''); if (html !== drawn) { acts.innerHTML = drawn = html; } acts.hidden = !html;
    place();
  }
  /** The picture stays sharp; only its lower edge, where the buttons are, runs out into a blur. */
  function paint(src) {
    if (src === art) return; art = src;
    if (!src) { cover.innerHTML = song ? AL.face(song.site || song.app) : ''; stage.style.removeProperty('--shape'); return; }
    const i = new Image(); i.alt = ''; i.onload = () => { if (art !== src) return; stage.style.setProperty('--shape', AL.clamp(i.naturalWidth / i.naturalHeight, 1, 16 / 9).toFixed(3)); const c = i.cloneNode(); c.className = 'soft'; cover.replaceChildren(i, c); place(); }; i.src = src;
  }
  const say = e => AL.toast(String(e));
  acts.addEventListener('click', async e => {
    const x = e.target.closest('[data-act]'); if (!x) return; const a = x.dataset.act; x.disabled = true;
    try {
      if (a === 'hide') { hidden = true; draw(); }
      else if (a === 'show') { hidden = false; draw(); }
      else if (a === 'pip') await (here() ? AL.invoke('pop_open', { url: null, label: dock.label }) : AL.pip(song));
      else if (a === 'watch') { hidden = false; await AL.invoke('dock_tab', { label: own(song) }); }
      else if (a === 'pull') { x.setAttribute('aria-busy', 'true'); hidden = false; const r = await AL.invoke('media_pull', { id: song.id }); AL.toast(r.exact ? T('Uygulamaya alındı, oradaki durduruldu.') : T('Tam adresi okunamadı, adıyla aradık. Doğru olanı seç.')); }
      else await AL.invoke('dock_do', { action: a });
    } catch (x) { say(x); }
    x.disabled = false; x.removeAttribute('aria-busy'); drawn = ''; draw();
  });
  AL.on('dock', d => { if (d.over) d = { label: '' }; const fresh = d.label !== dock.label; dock = d; if (fresh && d.label) { hidden = false; AL.invoke('media_choose', { id: d.plain ? 'own:' : 'tab:' + d.label }); } draw(); }); // what was just opened here is what the buttons are for
  AL.invoke('dock_state').then(d => { if (!d.over) dock = d; draw(); });

  const player = AL.music($('#sideMusic'), {
    side: true, spot: () => spotIn.open(), onArt: src => { paint(src); if (src) { const i = new Image(); i.alt = ''; i.src = src; $('#tbArt').replaceChildren(i); } else $('#tbArt').innerHTML = song ? AL.logo(song.site || song.app) || '' : ''; },
    open: async key => { if (key.startsWith('web:')) { hidden = false; await AL.invoke('dock_open', { url: key.slice(4) }); } else await AL.playFrom(key); },
    onSong: p => {
      song = p; if (!p) { paint(''); $('#tbArt').replaceChildren(); } draw();
      const t = $('#tbSong'), title = p ? p.title : ''; t.classList.toggle('idle', !!p && !p.playing); if (title) { if (!t.firstElementChild) t.innerHTML = '<b></b>'; AL.run(t.firstElementChild, title); } else t.replaceChildren();
      // A video that starts here fills its place by itself, once.
      if (on && here() && !dock.filled && VIDEO.includes(dock.site) && mine() && p.playing) AL.invoke('dock_do', { action: 'watch' }).catch(() => {});
    }
  });
  spotIn = AL.spotIn($('.side-in'), [stage, acts, $('#sideMusic')], { glow: $('.drawer>.glow'), login: () => AL.invoke('dock_open', { url: 'https://accounts.spotify.com/login?continue=https%3A%2F%2Fopen.spotify.com%2F', own: true }).catch(say) });
  AL.sidePlayer = { get on() { return on; }, get dock() { return dock; }, get song() { return song; } };
})();
