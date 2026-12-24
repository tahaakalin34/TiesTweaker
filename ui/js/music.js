/* Whatever is playing on this PC, and where to start music from. Windows tells us what plays, so there is nothing to sign in to here:
   people sign in in their own music program, or on its own site in the built-in browser. */
(function () {
  const { $, $$, esc } = AL;
  // name, its installed program, its site, where it stands in the list
  const CATALOG = [
    ['Spotify', /^spotify( music)?$/i, 'https://open.spotify.com/', 'spotify'], ['YouTube Music', /^(youtube music|yt music|ytmdesktop).*$/i, 'https://music.youtube.com/'], ['Apple Music', /^apple music$/i, 'https://music.apple.com/'],
    ['TIDAL', /^tidal$/i, 'https://listen.tidal.com/'], ['Deezer', /^deezer( music)?$/i, 'https://www.deezer.com/'], ['SoundCloud', /^soundcloud$/i, 'https://soundcloud.com/'], ['Amazon Music', /^amazon music$/i, 'https://music.amazon.com/'],
    ['foobar2000', /^foobar2000/i], ['MusicBee', /^musicbee$/i], ['AIMP', /^aimp$/i], ['Winamp', /^winamp$/i], ['VLC', /^vlc media player$/i], ['iTunes', /^itunes$/i], [T('Medya Yürütücü'), /^(medya yürütücü|media player)$/i],
    ['YouTube', null, 'https://www.youtube.com/', 'youtube'], ['Kick', /^kick$/i, 'https://kick.com/', 'live'], ['Twitch', /^twitch$/i, 'https://www.twitch.tv/', 'live']
  ];
  const GROUPS = [['spotify', ''], ['music', T('Diğer müzik oynatıcıları')], ['youtube', T('Video')], ['live', T('Canlı yayın')]], WATCH = ['YouTube', 'Kick', 'Twitch'];
  let apps;
  AL.apps = again => { if (!apps || again) apps = AL.invoke('list_apps').catch(() => []); return apps; };
  /** What music and video can be started from: installed programs, and the same services on the web. */
  AL.sources = async quick => { const all = quick ? [] : await AL.apps(); return CATALOG.map(([name, is, web, group = 'music']) => { const a = is && all.find(x => is.test(x.name)); return a || web ? { name, key: a ? a.id : 'web:' + web, app: !!a, web, group } : null; }).filter(Boolean); };
  AL.playFrom = (key, big = false) => key.startsWith('web:') ? AL.invoke('web_open', { url: key.slice(4), big }) : AL.invoke('launch_app', { id: key });
  /** What was typed for a stream: a link, or the streamer's name on that site. */
  AL.stream = (text, site) => { const t = text.trim().replace(/^@/, ''); if (!t) return ''; if (/^https?:|\.[a-z]{2,}(\/|$)/i.test(t)) return t; return site === 'YouTube' ? 'https://www.youtube.com/results?search_query=' + encodeURIComponent(t) : (site === 'Kick' ? 'https://kick.com/' : 'https://www.twitch.tv/') + encodeURIComponent(t.replace(/\s+/g, '')); };

  const icons = new Map();
  AL.icon = id => { if (!icons.has(id)) icons.set(id, AL.invoke('app_icon', { id }).catch(() => null)); return icons.get(id); };
  /** Fills every [data-icon] box with the program's own icon; without one the first letter stays. */
  AL.icons = root => $$('[data-icon]', root).forEach(async b => { const src = await AL.icon(b.dataset.icon); if (src) { const i = new Image(); i.alt = ''; i.src = src; b.replaceChildren(i); } });

  const G = { prev: 'M6 5v14M19 5.500v13L9 12z', next: 'M18 5v14M5 5.500v13L15 12z', play: 'M7 4.500v15L19.500 12z', pause: 'M7 5h3.500v14H7zM13.500 5H17v14h-3.500z', shuffle: 'M3 7h4l10 10h4M3 17h4l3-3M14 10l3-3h4M18.500 4.500L21 7l-2.500 2.500M18.500 14.500L21 17l-2.500 2.500' };
  Object.assign(G, { repeat: 'M4 11.500V9a3 3 0 0 1 3-3h12.500M16.500 3l3 3-3 3M20 12.500V15a3 3 0 0 1-3 3H4.500M7.500 21l-3-3 3-3', loud: 'M4 9.500v5h3.500L12 18.500v-13L7.500 9.500zM15.500 9a4.200 4.200 0 0 1 0 6M18 6.500a7.800 7.800 0 0 1 0 11', mute: 'M4 9.500v5h3.500L12 18.500v-13L7.500 9.500zM16 9.500l5 5M21 9.500l-5 5' });
  const glyph = n => `<svg viewBox="0 0 24 24" aria-hidden="true"${/shuffle|repeat|loud|mute/.test(n) ? ' class="thin-ic"' : ''}><path d="${G[n]}"/></svg>`;
  AL.PIP = '<svg viewBox="0 0 24 24" aria-hidden="true"><path d="M3 5h18v14H3z"/><path class="k" d="M12 11.500h6.500V16H12z"/></svg>';
  /** Puts what plays into the small window: a tab of ours moves there, another browser's page is opened there and paused where it was. */
  AL.pip = p => p.id.startsWith('tab:') ? AL.invoke('pop_open', { url: null, label: p.id.slice(4) }) : AL.invoke('media_pull', { id: p.id, pop: true });
  const clock = s => `${Math.floor(s / 60)}:${String(Math.floor(s % 60)).padStart(2, '0')}`;

  /** The colours of the cover, melted into the background around the player. The next cover fades in over the last one. */
  AL.glow = (box, src) => {
    clearTimeout(box.gone); const old = [...box.children], drop = l => setTimeout(() => l.forEach(x => x.remove()), 1300);
    // Between two songs there is no cover for a moment: that is not worth going dark.
    if (!src) { box.gone = setTimeout(() => { old.forEach(x => x.classList.remove('on')); drop(old); }, 3000); return; }
    if (old.length && old[old.length - 1].dataset.src === src) return;
    const i = new Image(); i.alt = ''; i.dataset.src = src;
    i.decode ? (i.src = src, i.decode().catch(() => {}).then(() => { box.append(i); i.offsetWidth; i.classList.add('on'); drop(old); })) : 0;
  };
  /** Text that runs back and forth when it does not fit. */
  AL.run = (box, text) => {
    if (box.dataset.run === text && box.dataset.w === String(box.clientWidth)) return;
    box.dataset.run = text; box.classList.add('run'); box.classList.remove('long');
    let i = box.firstElementChild; if (!i || i.tagName !== 'I') { i = document.createElement('i'); box.replaceChildren(i); } i.textContent = text;
    box.dataset.w = String(box.clientWidth); const more = i.offsetWidth - box.clientWidth;
    if (box.clientWidth && more > 2) { box.style.setProperty('--d', more + 'px'); box.style.setProperty('--t', (2.5 + more / 28).toFixed(1) + 's'); box.classList.add('long'); }
  };
  /** opts: side = the player at the side (its cover is drawn by onArt(src)), open(key) = how to open a source, mini = title bar size, big = opened from console mode, sources = false hides the list, onSong(song), inside(url, name) = opens a site in the overlay's own frame */
  AL.music = (el, opts = {}) => {
    let list = [], song = '', drag = false, timer, stop = false;
    el.innerHTML = `<div class="now"><span class="art" aria-hidden="true"></span><div class="what"><b></b><span></span><small></small></div>
      <div class="ctl"><button type="button" class="ic" data-do="shuffle" data-f hidden aria-label="${T`Karışık çal`}">${glyph('shuffle')}</button><button type="button" class="ic" data-do="prev" data-f aria-label="${T`Önceki şarkı`}">${glyph('prev')}</button><button type="button" class="ic ic--main" data-do="toggle" data-f aria-label="${T`Çal`}"></button><button type="button" class="ic" data-do="next" data-f aria-label="${T`Sonraki şarkı`}">${glyph('next')}</button><button type="button" class="ic" data-do="repeat" data-f>${glyph('repeat')}</button></div>
      <div class="seek"><span></span><input type="range" min="0" max="1000" value="0" data-f aria-label="${T`Şarkının neresi`}"><span></span></div>${opts.only ? `<div class="loud" hidden><button type="button" class="ic" data-do="mute" data-f></button><input type="range" min="0" max="100" step="1" data-f data-loud aria-label="${T`${opts.only} ses düzeyi`}"></div>` : ''}</div>
      <div class="players" role="group" aria-label="${T`Çalan yerler`}"></div><p class="msg" role="status"></p><div class="popbox" hidden></div>${opts.sources === false ? '' : `<div class="from">${GROUPS.map(([g, t]) => `${t ? `<h3>${t}</h3>` : ''}<div class="srcs srcs--${g}" data-group="${g}"></div>`).join('')}<form class="stream"><input type="text" data-f placeholder="${T`Yayıncı adı ya da link`}" aria-label="${T`Yayıncı adı ya da link`}" spellcheck="false" autocomplete="off"><button type="submit" class="btn btn--sm" data-f data-on="Kick">${AL.logo('Kick')}<span class="sr">${opts.inside ? T('Kick\'te aç') : T('Kick\'te küçük pencerede aç')}</span></button><button type="submit" class="btn btn--sm" data-f data-on="Twitch">${AL.logo('Twitch')}<span class="sr">${opts.inside ? T('Twitch\'te aç') : T('Twitch\'te küçük pencerede aç')}</span></button></form><p class="hint">${opts.inside ? T('Burada açılır, istersen oyunun üstüne küçük pencere olarak alırsın.') : T('Oyunun üstünde duran küçük pencerede açılır.')}</p></div>`}`;
    const q = s => $(s, el), say = (e, bad = true) => { const m = q('.msg'); m.textContent = e ? String(e) : ''; m.classList.toggle('msg--bad', bad); };
    const cur = () => list.find(p => p.chosen) || list[0], who = p => p.site || LANG.of(p.app);
    const from = p => p.last ? T`${p.site}, son çalan` : p.site && p.site !== p.app ? `${p.site}, ${LANG.of(p.app)}` : LANG.of(p.app);
    /** One row per place that plays something, each with its own button and volume. Rows are kept, so focus and dragging survive. */
    const rows = new Map(), moved = new Map();
    function places() {
      const box = q('.players'); box.hidden = list.length < 2;
      const place = p => p.site === 'Spotify' ? 0 : p.site === 'YouTube' ? 2 : WATCH.includes(p.site) ? 3 : 1, order = [...list].sort((a, b) => place(a) - place(b) || a.id.localeCompare(b.id));
      for (const [id, r] of rows) if (!order.some(p => p.id === id)) { r.remove(); rows.delete(id); }
      for (const p of order) {
        let r = rows.get(p.id);
        if (!r) {
          r = document.createElement('div'); r.className = 'pl'; r.dataset.id = p.id; rows.set(p.id, r);
          r.innerHTML = `<button type="button" class="pl-pick" data-f data-player><i></i><span><b></b><small></small></span></button><button type="button" class="ic" data-f data-ptoggle></button>${opts.mini || p.volume == null ? '' : '<input type="range" data-f data-pvol min="0" max="100" step="5">'}`;
          box.append(r);
        }
        if (box.children[order.indexOf(p)] !== r && !r.contains(document.activeElement)) box.insertBefore(r, box.children[order.indexOf(p)]);
        if (r.dataset.face !== who(p)) { r.dataset.face = who(p); $('i', r).outerHTML = AL.face(who(p)); } $('b', r).textContent = from(p); $('small', r).textContent = p.title;
        $('.pl-pick', r).setAttribute('aria-pressed', String(p === cur()));
        const t = $('[data-ptoggle]', r), kind = p.playing ? 'pause' : 'play'; if (t.dataset.kind !== kind) { t.innerHTML = glyph(kind); t.dataset.kind = kind; } t.setAttribute('aria-label', p.playing ? T`${who(p)}: duraklat` : T`${who(p)}: çal`);
        const v = $('[data-pvol]', r); if (v && Date.now() - (moved.get(p.id) || 0) > 1500) { v.value = Math.round((p.muted ? 0 : p.volume) * 100); v.style.setProperty('--p', v.value + '%'); v.setAttribute('aria-label', who(p) + ` ${T`ses düzeyi`}`); }
      }
    }
    async function read() {
      try { list = await AL.invoke('media_now'); if (opts.only) list = list.filter(p => p.site === opts.only); } catch (e) { list = []; }
      const p = cur(); el.classList.toggle('empty-now', !p);
      places(); live();
      const [b, s, small] = [q('.what b'), q('.what span'), q('.what small')];
      if (!p) { b.textContent = T('Çalan bir şey yok'); s.textContent = opts.sources === false ? '' : T('Aşağıdan bir yer seç.'); small.textContent = ''; q('.art').replaceChildren(); song = ''; delete b.dataset.run; b.classList.remove('run', 'long'); if (opts.onSong) opts.onSong(p); return; }
      AL.run(b, p.title); s.textContent = p.artist; small.textContent = from(p);
      const pip = q('[data-pip]'), w = WATCH.includes(p.site) && !p.last; if (pip) pip.hidden = !w || p.id === 'tab:' + pop.label;
      const t = q('[data-do=toggle]'), kind = p.playing ? 'pause' : 'play'; if (t.dataset.kind !== kind) { t.innerHTML = glyph(kind); t.dataset.kind = kind; t.setAttribute('aria-label', p.playing ? T('Duraklat') : T('Çal')); }
      q('[data-do=prev]').disabled = !p.canPrev; q('[data-do=next]').disabled = !p.canNext;
      const sh = q('[data-do=shuffle]'); sh.hidden = p.shuffle == null; sh.setAttribute('aria-pressed', String(!!p.shuffle));
      const rp = q('[data-do=repeat]'), mode = p.repeat || 0; rp.hidden = p.repeat == null; rp.dataset.mode = mode; rp.setAttribute('aria-pressed', String(mode > 0)); rp.setAttribute('aria-label', [T('Tekrar kapalı'), T('Liste tekrarlanıyor'), T('Şarkı tekrarlanıyor')][mode]);
      loud(p);
      const seek = q('.seek'), r = q('.seek input'); seek.hidden = !(p.length > 1); r.disabled = !p.canSeek;
      if (p.length > 1 && !drag) { r.value = 1000 * p.position / p.length; r.style.setProperty('--p', `${100 * p.position / p.length}%`); seek.firstElementChild.textContent = clock(p.position); seek.lastElementChild.textContent = clock(p.length); }
      if (opts.onSong) opts.onSong(p);
      const key = p.id + p.title + p.artist;
      if (key !== song) {
        song = key; const box = q('.art'); box.innerHTML = AL.logo(who(p)) || ''; if (opts.onArt) opts.onArt('');
        // Players often send the picture a moment after the title.
        for (const wait of [0, 1200, 2500]) { await new Promise(r => setTimeout(r, wait)); if (song !== key) return; const src = await AL.invoke('media_art', { id: p.id }).catch(() => null); if (src && song === key) { if (opts.onArt) opts.onArt(src); const i = new Image(); i.alt = ''; i.src = src; box.replaceChildren(i); return; } }
      }
    }
    /** Spotify's own volume, in its card. While a hand is on it, what comes back is older than what is shown. */
    let touched = 0, sent;
    function loud(p) {
      const box = q('.loud'); if (!box) return; box.hidden = p.volume == null || p.last; if (box.hidden || Date.now() - touched < 2500) return;
      const v = Math.round(p.muted ? 0 : p.volume * 100), r = $('input', box); r.value = v; face(v);
    }
    function face(v) { const b = q('[data-do=mute]'), k = v > 0 ? 'loud' : 'mute'; q('[data-loud]').style.setProperty('--p', v + '%'); if (b.dataset.kind !== k) { b.dataset.kind = k; b.innerHTML = glyph(k); b.setAttribute('aria-label', v > 0 ? T('Sesi kapat') : T('Sesi aç')); } }
    if (q('.loud')) q('[data-loud]').addEventListener('input', e => { const v = +e.target.value, p = cur(); touched = Date.now(); face(v); clearTimeout(sent); if (p) sent = setTimeout(() => AL.invoke('media_do', { id: p.id, action: 'volume', value: v / 100 }).then(() => say(), say), 120); });
    const act = async (action, value = null) => { const p = cur(); if (!p) return; say(p.last ? T`${p.site} açılıyor…` : '', false); const main = q('[data-do=toggle]'); if (p.last) main.setAttribute('aria-busy', 'true'); try { await AL.invoke('media_do', { id: p.id, action, value }); if (p.last) say(); } catch (e) { say(e); } main.removeAttribute('aria-busy'); setTimeout(read, 250); };
    el.addEventListener('click', async e => {
      const b = e.target.closest('button'); if (!b || b.disabled) return;
      if (b.dataset.do === 'mute') { const p = cur(); if (!p) return; touched = 0; act('mute', +(b.dataset.kind === 'loud')); }
      else if (b.dataset.do === 'repeat') act('repeat', (+b.dataset.mode + 1) % 3);
      else if (b.dataset.do) act(b.dataset.do, b.dataset.do === 'shuffle' ? +(b.getAttribute('aria-pressed') !== 'true') : null);
      if ('player' in b.dataset) { await AL.invoke('media_choose', { id: b.closest('.pl').dataset.id }); read(); }
      if ('ptoggle' in b.dataset) { say(); try { await AL.invoke('media_do', { id: b.closest('.pl').dataset.id, action: 'toggle', value: null }); } catch (x) { say(x); } setTimeout(read, 250); }
      if (b.dataset.src || b.dataset.alt) { say(); b.setAttribute('aria-busy', 'true'); try { await open(shown.find(s => s.name === (b.dataset.src || b.dataset.alt)), !!b.dataset.alt); } catch (x) { say(x); } b.removeAttribute('aria-busy'); }
      if ('front' in b.dataset) { try { await AL.invoke('outside_front'); if (opts.onOpen) opts.onOpen(); } catch (x) { say(x); } }
      if ('pip' in b.dataset) { b.setAttribute('aria-busy', 'true'); try { await AL.pip(cur()); say(); } catch (x) { say(x); } b.removeAttribute('aria-busy'); read(); }
      if (b.dataset.pop) { try { await AL.invoke('pop_do', { action: b.dataset.pop, value: b.dataset.v || null }); } catch (x) { say(x); } }
    });
    let sending;
    q('.players').addEventListener('input', e => { const id = e.target.closest('.pl').dataset.id, v = +e.target.value; moved.set(id, Date.now()); e.target.style.setProperty('--p', v + '%'); clearTimeout(sending); sending = setTimeout(() => AL.invoke('media_do', { id, action: 'volume', value: v / 100 }).catch(say), 60); });
    const r = q('.seek input');
    r.addEventListener('input', () => { drag = true; r.style.setProperty('--p', r.value / 10 + '%'); });
    r.addEventListener('change', async () => { const p = cur(); if (p) await act('seek', p.length * r.value / 1000); setTimeout(() => { drag = false; }, 400); });
    // ---------- where to start from ----------
    let shown = [], pop = { label: '' };
    const alive = s => list.find(p => p.site === s.name && !p.last), old = s => list.find(p => p.site === s.name && p.last);
    /** Over a game and in console mode music opens in the browser people already use; next to the desktop window it opens inside. */
    const outside = s => !opts.inside && !s.app && opts.big && s.group !== 'youtube' && s.group !== 'live';
    async function open(s, alt) {
      const live = alive(s), music = !WATCH.includes(s.name);
      if (opts.inside && s.web && !alt) return opts.inside(s.web, s.name);
      if (opts.spot && s.name === 'Spotify' && !alt && await opts.spot()) return;
      if (opts.inside && s.app && alt) { await AL.playFrom(s.key); if (opts.onOpen) opts.onOpen(); return; }
      if (!alt && live && music) { await AL.invoke('media_choose', { id: live.id }); return read(); }
      if (!alt && s.app) { await AL.playFrom(s.key); if (opts.onOpen) opts.onOpen(); return; }
      if (alt ? !outside(s) : outside(s)) {
        const was = old(s); if (was) { await AL.invoke('media_choose', { id: was.id }); read(); }
        const r = await AL.invoke('outside_open', { url: s.web });
        say(r.there ? T`${s.name} sekmesi tarayıcında hazır.` : T`${s.name} tarayıcında açıldı.`, false);
        if (r.stayed) q('.msg').insertAdjacentHTML('beforeend', ` <button type="button" class="btn btn--sm" data-f data-front>${T`Tarayıcıya geç`}</button>`);
        return;
      }
      if (opts.open) await opts.open('web:' + s.web); else await AL.playFrom('web:' + s.web, !!opts.big);
      if (opts.onOpen) opts.onOpen();
    }
    const about = s => { const l = alive(s), o = old(s); return l ? (l.playing ? T('Çalıyor') : T('Duraklatıldı')) : o ? T`Son çalan: ${o.title}` : s.app && !(opts.inside && s.web) ? T('Yüklü uygulama') : opts.inside && s.web ? T('Burada aç') : outside(s) ? T('Tarayıcında aç') : opts.side ? T('Burada aç') : T('Uygulamada aç'); };
    function live() { for (const s of shown) { const t = el.querySelector(`[data-src="${CSS.escape(s.name)}"] small`); if (t && t.textContent !== about(s)) t.textContent = about(s); } }
    const OUT = '<svg viewBox="0 0 24 24" aria-hidden="true"><path d="M14 4h6v6M20 4l-9 9M18 14v6H4V6h6"/></svg>', IN = '<svg viewBox="0 0 24 24" aria-hidden="true"><path d="M4 5h16v14H4zM4 9h16"/></svg>';
    async function sources() {
      if (opts.sources === false) return;
      for (const quick of [true, false]) { const next = await AL.sources(quick); if (quick || next.some(s => s.app)) { shown = next; draw(); } }
    }
    function draw() {
      const f = document.activeElement, had = f && f.closest && f.closest('.from') && el.contains(f) && (f.dataset.src ? ['src', f.dataset.src] : f.dataset.alt ? ['alt', f.dataset.alt] : null);
      for (const box of $$('.srcs', el)) box.innerHTML = shown.filter(s => s.group === box.dataset.group).map(s => { const alt = !s.web ? '' : opts.inside && s.app ? T('Uygulamasını aç') : s.app || !outside(s) ? T('Tarayıcında aç') : T('Uygulamada aç'); return `<div class="src"><button type="button" data-f data-src="${esc(s.name)}">${AL.logo(s.name) || `<i${s.app ? ` data-icon="${esc(s.key)}"` : ''}>${esc(s.name[0])}</i>`}<span>${esc(s.name)}<small>${esc(about(s))}</small></span></button>${alt ? `<button type="button" class="alt" data-f data-alt="${esc(s.name)}" aria-label="${esc(s.name)}: ${alt}" title="${alt}">${alt === 'Uygulamada aç' ? IN : OUT}</button>` : ''}</div>`; }).join('');
      AL.icons(q('.from'));
      if (had) { const n = el.querySelector(`[data-${had[0]}="${CSS.escape(had[1])}"]`); if (n) n.focus({ preventScroll: true }); }
    }
    sources();
    const form = q('.stream');
    if (form) form.addEventListener('submit', async e => {
      e.preventDefault(); const i = $('input', form), site = (e.submitter && e.submitter.dataset.on) || AL.store.get('streams', 'Kick'), url = AL.stream(i.value, site); if (!url) { i.focus(); return; }
      AL.store.set('streams', site); say(T('Yayın açılıyor…'), false);
      try { if (opts.inside) await opts.inside(url, site); else await AL.invoke('pop_open', { url, label: null }); say(); i.value = ''; } catch (x) { say(x); }
    });
    // ---------- the small window ----------
    const CORNERS = [['tl', T('Sol üst'), 'M4 4h8v6H4z'], ['tr', T('Sağ üst'), 'M12 4h8v6h-8z'], ['bl', T('Sol alt'), 'M4 14h8v6H4z'], ['br', T('Sağ alt'), 'M12 14h8v6h-8z']];
    function box(p) {
      pop = p; const b = q('.popbox'); b.hidden = !p.label; if (!p.label) return;
      const had = document.activeElement && b.contains(document.activeElement) ? [document.activeElement.dataset.pop, document.activeElement.dataset.v] : null;
      b.innerHTML = `<div class="poph">${AL.face(p.site)}<div><b>Küçük pencere</b><small>${esc(p.title)}</small></div><button type="button" class="btn btn--sm" data-f data-pop="close">${T`Kapat`}</button></div><div class="popc"><div class="pick corners" role="group" aria-label="${T`Köşe`}">${CORNERS.map(([k, t, d]) => `<button type="button" data-f data-pop="corner" data-v="${k}" aria-pressed="${p.corner === k}" aria-label="${t}" title="${t}"><svg viewBox="0 0 24 24" aria-hidden="true"><path class="o" d="M2.500 2.500h19v19h-19z"/><path d="${d}"/></svg></button>`).join('')}</div><div class="pick" role="group" aria-label="${T`Boyut`}">${[[320, T('Küçük')], [480, T('Orta')], [720, T('Büyük')]].map(([v, t]) => `<button type="button" data-f data-pop="size" data-v="${v}" aria-pressed="${p.width === v}">${t}</button>`).join('')}</div></div>`;
      if (had && had[0]) { const f = [...b.querySelectorAll('[data-pop]')].find(x => x.dataset.pop === had[0] && x.dataset.v === had[1]); if (f) f.focus({ preventScroll: true }); }
    }
    AL.on('pop', p => { if (!stop) box(p); }); AL.invoke('pop_state').then(box).catch(() => {});
    if (opts.big) q('.now').insertAdjacentHTML('afterend', `<button type="button" class="btn btn--sm pip" data-f data-pip hidden>${AL.PIP}${T`Küçük pencerede izle`}</button>`);
    const loop = async () => { if (stop) return; if (!document.hidden && !AL.paused && (!opts.when || opts.when())) await read(); timer = setTimeout(loop, opts.mini ? 3000 : 1000); };
    loop();
    return { refresh: read, act, stop: () => { stop = true; clearTimeout(timer); } };
  };

  /** Volume of every program that has made a sound. */
  AL.mixer = el => {
    let busy = 0;
    const draw = async () => {
      if (document.hidden || AL.paused || Date.now() - busy < 2500 || el.contains(document.activeElement) && el.dataset.drawn) return;
      const all = await AL.invoke('mixer').catch(() => []);
      el.dataset.drawn = all.length ? '1' : '';
      el.innerHTML = all.length ? all.map(c => `<div class="chan" data-n="${esc(c.name)}"><button type="button" class="ic" data-f data-mute aria-pressed="${c.muted}" aria-label="${T`${esc(c.label)} sesini kapat`}"><svg viewBox="0 0 24 24" aria-hidden="true"><path d="M4 9.500h4L13 5v14l-5-4.500H4z"/>${c.muted ? '<path class="ln" d="M16.500 9l5 6M21.500 9l-5 6"/>' : '<path class="ln" d="M16.500 9.500v5M20 7v10"/>'}</svg></button><label><span>${esc(c.label)}</span><input type="range" data-f min="0" max="100" step="2" value="${Math.round(c.volume * 100)}" style="--p:${Math.round(c.volume * 100)}%"></label><output>${Math.round(c.volume * 100)}</output></div>`).join('') : `<p class="muted">${T`Ses çıkaran bir program yok.`}</p>`;
    };
    const send = row => { busy = Date.now(); const v = +$('input', row).value; $('output', row).textContent = v; $('input', row).style.setProperty('--p', v + '%'); AL.invoke('set_volume', { name: row.dataset.n, volume: v / 100, muted: $('[data-mute]', row).getAttribute('aria-pressed') === 'true' }).catch(() => {}); };
    el.addEventListener('input', e => send(e.target.closest('.chan')));
    el.addEventListener('click', e => { const b = e.target.closest('[data-mute]'); if (!b) return; b.setAttribute('aria-pressed', String(b.getAttribute('aria-pressed') !== 'true')); send(b.closest('.chan')); b.blur(); busy = 0; draw(); });
    draw(); const t = setInterval(draw, 2500);
    return { refresh: draw, stop: () => clearInterval(t) };
  };
})();
