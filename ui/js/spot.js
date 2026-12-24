/* Spotify in our own look: what plays, the user's lists, search. The lists come from Spotify's page, which the linked browser runs unseen
   (see app/src/spot.rs); play, pause and the rest go through the same player as everywhere else. */
(function () {
  const { $, $$, esc } = AL, URL_ = 'https://open.spotify.com/', LIKED = 'spotify:collection:tracks';
  const P = { back: 'M14.500 5l-7 7 7 7', find: 'M10.500 4a6.500 6.500 0 1 0 0 13 6.500 6.500 0 0 0 0-13zM15.500 15.500L21 21', x: 'M6 6l12 12M18 6L6 18' }, svg = p => `<svg viewBox="0 0 24 24" aria-hidden="true"><path d="${P[p]}"/></svg>`;
  const PLAY = '<svg viewBox="0 0 24 24" aria-hidden="true"><path d="M7 4.500v15L19.500 12z"/></svg>', HEART = '<svg viewBox="0 0 24 24" aria-hidden="true"><path d="M12 20S3.500 14.800 3.500 9.200C3.500 6.500 5.600 4.500 8 4.500c1.700 0 3.200 1 4 2.500.8-1.500 2.300-2.500 4-2.500 2.400 0 4.500 2 4.500 4.700C20.500 14.800 12 20 12 20z"/></svg>';

  // ---------- pictures: a few at a time, only for rows that are seen ----------
  const have = new Map(), queue = []; let busy = 0;
  const pump = () => { while (busy < 4 && queue.length) { const [uri, done] = queue.shift(); busy++; AL.invoke('spot_cover', { uri }).catch(() => null).then(s => { have.set(uri, s); done(s); busy--; pump(); }); } };
  const cover = (box, uri) => { const put = s => { if (s && box.isConnected) { const i = new Image(); i.alt = ''; i.src = s; box.replaceChildren(i); } }; if (have.has(uri)) put(have.get(uri)); else { queue.push([uri, put]); pump(); } };
  const eye = new IntersectionObserver(l => l.forEach(e => { if (e.isIntersecting) { eye.unobserve(e.target); cover(e.target, e.target.dataset.cover); } }), { rootMargin: '80px' });

  /** Which way Spotify can come into the panel: 'here' (its lists), 'page' (signed in in our own browser) or 'ask'. */
  AL.spotWay = a => { const s = a && a.services.find(s => s.name === 'Spotify'); return !s ? 'ask' : s.via ? 'here' : s.signed ? 'page' : 'ask'; };

  /** o: glow = where the colours of the cover go, login() -> signing in in our own browser, linked() -> after a browser was picked */
  AL.spot = (el, o = {}) => {
    el.classList.add('sp');
    el.innerHTML = `<i class="sp-back glow" aria-hidden="true"></i><div class="sp-now"><div class="music"></div></div>
      <form class="sp-find">${svg('find')}<input type="text" data-f spellcheck="false" autocomplete="off" placeholder="${T`Şarkı, sanatçı ya da liste ara`}" aria-label="${T`Spotify'da ara`}"><button type="button" class="ic" data-f data-clear aria-label="${T`Aramayı temizle`}" hidden>${svg('x')}</button></form>
      <div class="sp-top"><button type="button" class="ic" data-f data-home aria-label="${T`Geri`}">${svg('back')}</button><h3></h3><button type="button" class="btn btn--sm" data-f data-all>${PLAY}${T`Çal`}</button></div>
      <div class="sp-list" role="list"></div><p class="sp-say" role="status"></p>`;
    const list = $('.sp-list', el), head = $('h3', el), input = $('input', $('.sp-find', el)), say = $('.sp-say', el);
    let on = false, at = { kind: 'none' }, lib = [], saved = false, shown = null, turn = 0, song = null, more = false, by = '';
    const tell = (t, bad) => { say.textContent = t ? String(t) : ''; say.classList.toggle('msg--bad', !!bad); };
    const music = AL.music($('.music', el), { sources: false, only: 'Spotify', when: () => on, onSong: p => { song = p && p.site === 'Spotify' ? p : null; mark(); }, onArt: s => AL.glow(o.glow || $('.sp-back', el), s) });

    const face = x => x.uri === LIKED ? `<i class="spr-pic liked">${HEART}</i>` : `<i class="spr-pic${x.uri.includes(':artist:') ? ' round' : ''}" data-cover="${esc(x.uri)}">${esc([...x.title][0] || '')}</i>`;
    const item = x => `<div class="spr" role="listitem" data-key="${esc(x.uri)}"><button type="button" class="spr-go" data-f data-open="${esc(x.uri)}">${face(x)}<span><b>${esc(x.title)}</b><small>${esc(x.sub)}</small></span></button><button type="button" class="ic" data-f data-play="${esc(x.uri)}" aria-label="${T`${esc(x.title)}: çal`}">${PLAY}</button></div>`;
    const track = x => `<div class="spr spr--t" role="listitem" data-key="${esc(key(x))}"><button type="button" class="spr-go" data-f data-song="${esc(JSON.stringify(x))}"><i class="spr-n">${x.n || PLAY}</i><span><b>${esc(x.title)}</b><small>${esc(x.by)}</small></span><time>${esc(x.time)}</time></button></div>`;
    const key = x => x.n + x.uri + x.title + x.by;
    const wait = n => { list.innerHTML = Array.from({ length: n }, () => '<div class="spr spr--wait"><i class="spr-pic"></i><span><b></b><small></small></span></div>').join(''); };
    const watch = () => $$('[data-cover]', list).forEach(b => { if (!b.firstElementChild) eye.observe(b); });
    function mark() { for (const r of $$('[data-song]', list)) { const x = JSON.parse(r.dataset.song); if (song && !song.last && song.title === x.title) r.setAttribute('aria-current', 'true'); else r.removeAttribute('aria-current'); } }
    /** Draws rows; `add` keeps what is there, so the place in the list and the focus stay. */
    function rows(l, how, add) {
      if (!add) { list.replaceChildren(); list.scrollTop = 0; }
      const there = new Set($$('[data-key]', list).map(r => r.dataset.key)), fresh = l.filter(x => !there.has(how === track ? key(x) : x.uri));
      list.insertAdjacentHTML('beforeend', fresh.map(how).join('')); watch(); mark(); return fresh.length;
    }
    function top(title, back, all) { head.textContent = title; $('[data-home]', el).hidden = !back; $('[data-all]', el).hidden = !all; $('[data-clear]', el).hidden = !input.value; }
    const mine = () => { at = { kind: 'lib' }; more = false; input.value = ''; top(T('Kitaplığın'), false, false); rows(lib, item); if (!lib.length) tell(T('Kitaplığında henüz bir şey yok.')); };
    /** What stands in the middle of Spotify's page: songs first, then lists and albums. */
    function middle(v, title, all) { top(title, true, all); list.replaceChildren(); if (v.tracks.length) rows(v.tracks, track, true); if (v.items.length) { if (v.tracks.length) list.insertAdjacentHTML('beforeend', `<h4>${T`Listeler ve albümler`}</h4>`); rows(v.items, item, true); } list.scrollTop = 0; more = false; if (!v.tracks.length && !v.items.length) tell(T('Bir şey bulunamadı.')); }

    function ask(a) {
      at = { kind: 'ask' }; top('', false, false); el.classList.add('sp--ask');
      const l = a ? a.browsers.filter(b => !b.copy) : [];
      list.innerHTML = `<div class="sp-ask"><h3>${T`Spotify hangi tarayıcında açık?`}</h3><p>${T`Listelerin ve şarkıların o hesapla buraya gelir. Şifren sorulmaz, okunmaz.`}</p>${l.map(b => `<button type="button" class="btn" data-f data-from="${esc(b.name)}">${AL.logo(b.name) || ''}${esc(b.name)}</button>`).join('')}<button type="button" class="btn btn--quiet" data-f data-login>${T`Burada giriş yap`}</button></div>`;
    }
    async function start() {
      const me = ++turn, [a, old] = await Promise.all([(o.accounts && o.accounts()) || AL.invoke('accounts').catch(() => null), lib.length ? [] : AL.invoke('spot_saved').catch(() => [])]); if (me !== turn) return;
      if (!lib.length && old.length) { lib = old; saved = true; } // last time's, until the page has loaded
      if (AL.spotWay(a) !== 'here') return ask(a);
      by = a.services.find(s => s.name === 'Spotify').via.replace('Microsoft ', ''); el.classList.remove('sp--ask');
      if (at.kind === 'none' || at.kind === 'ask' || at.kind === 'out') { if (lib.length) mine(); else { at = { kind: 'wait' }; top(T('Kitaplığın'), false, false); wait(7); tell(T('Spotify açılıyor…')); } }
      try {
        const v = await AL.invoke('spot_open'); if (me !== turn) return; tell('');
        if (!v.signed) { at = { kind: 'out' }; el.classList.add('sp--ask'); top('', false, false); list.innerHTML = `<div class="sp-ask"><h3>${T`${esc(by)} içinde Spotify hesabı açık değil`}</h3><p>${T`Orada bir kez giriş yap, sonra burası kendiliğinden dolar.`}</p><button type="button" class="btn" data-f data-sign>${T`Giriş penceresini aç`}</button><button type="button" class="btn btn--quiet" data-f data-again>${T`Yeniden dene`}</button></div>`; return; }
        const names = () => lib.map(x => x.uri + x.title + x.sub).join(), was = names(); lib = saved ? v.library : v.library.concat(lib.filter(x => !v.library.some(y => y.uri === x.uri))); saved = false;
        if (at.kind === 'wait' || (at.kind === 'lib' && names() !== was)) { const y = list.scrollTop; mine(); list.scrollTop = y; }
      } catch (e) { if (me !== turn) return; if (at.kind === 'wait') { list.replaceChildren(); at = { kind: 'none' }; } tell(e, true); }
    }
    async function go(x) {
      const me = ++turn; at = { kind: 'list', uri: x.uri }; top(x.title, true, true); wait(6); list.scrollTop = 0; tell('');
      try { const v = await AL.invoke('spot_go', { uri: x.uri }); if (me === turn) { shown = v; middle(v, x.title, true); } } catch (e) { if (me === turn) { list.replaceChildren(); tell(e, true); } }
    }
    async function find(q) {
      const me = ++turn; at = { kind: 'find', q }; top(T`"${q}" için`, true, false); wait(6); tell('');
      try { const v = await AL.invoke('spot_search', { text: q }); if (me === turn) { shown = v; middle(v, T`"${q}" için`, false); } } catch (e) { if (me === turn) { list.replaceChildren(); tell(e, true); } }
    }
    async function play(b, args) {
      if (b.hasAttribute('aria-busy')) return; b.setAttribute('aria-busy', 'true'); tell('');
      try { await AL.invoke('spot_play', args); AL.sound('ok'); for (const ms of [500, 900, 1600]) { await new Promise(r => setTimeout(r, ms)); const l = await AL.invoke('media_now').catch(() => []), s = l.find(p => p.site === 'Spotify' && !p.last); if (s) { if (!s.chosen) await AL.invoke('media_choose', { id: s.id }); music.refresh(); if (s.playing) break; } } }
      catch (e) { AL.sound('error'); tell(e, true); }
      b.removeAttribute('aria-busy');
    }
    /** One step back: from a list or a search to the library. False = already there. */
    const back = () => { if (at.kind !== 'list' && at.kind !== 'find') return false; turn++; tell(''); mine(); const f = $('[data-f]', list); if (f) f.focus({ preventScroll: true }); return true; };
    el.addEventListener('click', async e => {
      const b = e.target.closest('button'); if (!b) return; const d = b.dataset, of = u => lib.concat(shown ? shown.items : []).find(x => x.uri === u);
      if (d.open && /:(track|episode):/.test(d.open)) play(b, { uri: d.open });
      else if (d.open) { AL.sound('tab'); go(of(d.open) || { uri: d.open, title: $('b', b).textContent }); }
      else if (d.play) play(b, { uri: d.play });
      else if (d.song) { const x = JSON.parse(d.song); play(b, { uri: x.uri, title: x.title, by: x.by, n: x.n }); }
      else if ('all' in d) play(b, { uri: at.uri });
      else if ('home' in d || 'clear' in d) { AL.sound('back'); if (!back()) { input.value = ''; b.hidden = true; } if ('clear' in d) input.focus(); }
      else if (d.from) { b.setAttribute('aria-busy', 'true'); try { await AL.invoke('accounts_from', { browser: d.from }); if (o.linked) o.linked(); await start(); } catch (x) { tell(x, true); b.removeAttribute('aria-busy'); } }
      else if ('login' in d) o.login();
      else if ('sign' in d) { try { await AL.invoke('web_open', { url: URL_, big: false }); if (o.away) o.away(); } catch (x) { tell(x, true); } }
      else if ('again' in d) start();
    });
    let typed; input.addEventListener('input', () => { $('[data-clear]', el).hidden = !input.value; clearTimeout(typed); const q = input.value.trim(); if (q.length > 1) typed = setTimeout(() => find(q), 700); else if (!q) back(); });
    $('.sp-find', el).addEventListener('submit', e => { e.preventDefault(); clearTimeout(typed); const q = input.value.trim(); if (q && !(at.kind === 'find' && at.q === q)) find(q); });
    list.addEventListener('scroll', async () => {
      if (more || !['lib', 'list'].includes(at.kind) || list.scrollTop + list.clientHeight < list.scrollHeight - 240) return;
      more = true; const me = turn, kind = at.kind;
      try { const v = await AL.invoke('spot_more', { library: kind === 'lib' }); if (me !== turn || at.kind !== kind) return; if (kind === 'lib') { const n = rows(v.library, item, true); lib = lib.concat(v.library.filter(x => !lib.some(y => y.uri === x.uri))); more = !n; } else more = !rows(v.tracks, track, true); } catch (e) { more = false; }
    });
    return {
      music, back,
      open() { on = true; start(); music.refresh(); },
      close() { on = false; turn++; if (at.kind === 'wait') at = { kind: 'none' }; AL.invoke('spot_rest').catch(() => {}); }
    };
  };
  /** The same view where a player already is: it takes the place of `rest` until the user goes back. o as above. */
  AL.spotIn = (host, rest, o = {}) => {
    const box = document.createElement('div'); box.className = 'sp-box'; box.hidden = true; box.innerHTML = `<button type="button" class="btn btn--sm" data-f>${svg('back')}${T`Oynatıcı`}</button><div></div>`; host.append(box);
    let view; const out = () => { if (box.hidden) return; box.hidden = true; rest.forEach(x => { x.hidden = false; }); view.close(); };
    $('button', box).addEventListener('click', () => { AL.sound('back'); if (!view.back()) out(); });
    return { out, get on() { return !box.hidden; }, back: () => !box.hidden && (view.back() || (out(), true)), /** false = our own browser shows it */ async open() {
      if (AL.spotWay(await AL.invoke('accounts').catch(() => null)) === 'page') return false;
      view = view || AL.spot(box.lastElementChild, { away: out, ...o, login: () => { out(); o.login(); } }); rest.forEach(x => { x.hidden = true; }); box.hidden = false; view.open(); return true;
    } };
  };
})();
