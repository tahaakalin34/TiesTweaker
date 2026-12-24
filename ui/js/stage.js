/* Everything that opens in the overlay opens inside its panel, between the panel's head and foot. Spotify is drawn by us (spot.js); YouTube,
   Kick, Twitch, Discord and other pages are separate views that are told where the hole in the panel is. */
(function () {
  const { $, $$, esc } = AL;
  const TABS = [['Spotify', 'https://open.spotify.com/', T('Spotify\'da ara'), q => 'https://open.spotify.com/search/' + encodeURIComponent(q)], ['YouTube', 'https://www.youtube.com/', T('YouTube\'da ara'), q => 'https://www.youtube.com/results?search_query=' + encodeURIComponent(q)],
    ['Kick', 'https://kick.com/', T('Yayıncı adı'), q => AL.stream(q, 'Kick')], ['Twitch', 'https://www.twitch.tv/', T('Yayıncı adı'), q => AL.stream(q, 'Twitch')], ['Discord', 'https://discord.com/app', '', q => q], ['Web', 'https://www.google.com/', T('Adres ya da arama'), q => q]];
  const VIDEO = ['YouTube', 'Kick', 'Twitch', 'Netflix'];
  const P = { back: 'M14.500 5l-7 7 7 7', page: 'M4 5h16v14H4zM4 10h16M10 10v9', play: 'M7 4.500v15L19.500 12z', pip: 'M3 5h18v14H3zM12 11.500h6.500V16H12z', out: 'M14 4h6v6M20 4l-9 9M18 14v6H4V6h6', x: 'M6 6l12 12M18 6L6 18', find: 'M10.500 4a6.500 6.500 0 1 0 0 13 6.500 6.500 0 0 0 0-13zM15.500 15.500L21 21' };
  const svg = p => `<svg viewBox="0 0 24 24" aria-hidden="true"><path d="${P[p]}"/></svg>`;
  /** o: say(error), song() -> what the panel's buttons steer, changed(on), refresh() */
  AL.stage = o => {
    const pbody = $('.pbody'); const el = document.createElement('section'); el.className = 'inside'; el.hidden = true; el.setAttribute('aria-label', T('Overlay ekranı'));
    el.innerHTML = `<header class="ihead"><div class="itabs" role="group" aria-label="${T`Site`}">${TABS.map(([n]) => `<button type="button" data-f data-tab="${n}" aria-pressed="false">${AL.logo(n) || `<i class="logo web">${svg('page')}</i>`}<span>${n}</span></button>`).join('')}</div>
      <form class="ifind"><input type="text" data-f spellcheck="false" autocomplete="off"><button type="submit" class="ic" data-f aria-label="${T`Ara`}">${svg('find')}</button></form><div class="iacts"></div></header>
      <p class="ihint" hidden></p><div class="ispot" hidden></div><div class="ihole"><span role="status"></span></div>`;
    document.body.append(el);
    const hole = $('.ihole', el), acts = $('.iacts', el), input = $('input', el), hint = $('.ihint', el), spotBox = $('.ispot', el);
    const spot = AL.spot(spotBox, { accounts: () => accounts, glow: $('.panel>.glow'), away: () => o.hide(), login: () => { native(false); AL.invoke('dock_open', { url: 'https://accounts.spotify.com/login?continue=https%3A%2F%2Fopen.spotify.com%2F', over: true, own: true }).catch(o.say); } });
    /** Our own Spotify view instead of a page. */
    function native(yes) { if (yes === !spotBox.hidden) return; spotBox.hidden = !yes; hole.hidden = yes; if (yes) spot.open(); else spot.close(); }
    let on = false, awake = false, moving = false, tab = '', dock = { label: '' }, sent = '', drawn = '', accounts = null;
    const here = () => !!dock.label, song = () => o.song(), mine = () => { const s = song(); return here() && !dock.guest && s && (s.id === 'tab:' + dock.label || (dock.plain && s.id.startsWith('own:'))); };

    function place() {
      const show = on && awake && here() && spotBox.hidden && !moving && !$('dialog[open]'), r = hole.getBoundingClientRect();
      const v = show && dock.wide ? [0, 0, innerWidth, innerHeight] : show ? [r.left, r.top, r.width, r.height].map(Math.round) : [0, 0, 0, 0], key = dock.label + v;
      document.body.classList.toggle('holed', !!(show && dock.guest && !dock.loading));
      if (key !== sent) { sent = key; AL.place(v, true, () => { sent = ''; }); }
    }
    setInterval(() => { if (awake) place(); }, 150); addEventListener('resize', place); new ResizeObserver(place).observe(hole);

    const btn = (a, icon, text, wide) => `<button type="button" class="${wide ? 'btn btn--sm' : 'ic'}" data-f data-i="${a}" aria-label="${text}" title="${text}">${svg(icon)}${wide || ''}</button>`;
    function draw() {
      const mineToo = !spotBox.hidden, site = mineToo ? 'Spotify' : dock.site, guest = !mineToo && dock.guest, video = VIDEO.includes(site), hit = mineToo ? 'Spotify' : TABS.some(t => t[0] === site) ? site : here() ? 'Web' : tab;
      if (hit && hit !== tab) tab = hit;
      $$('[data-tab]', el).forEach(b => b.setAttribute('aria-pressed', String(b.dataset.tab === tab)));
      const t = TABS.find(t => t[0] === tab); if (t) { input.placeholder = t[2]; input.setAttribute('aria-label', t[2]); }
      $('.ifind', el).hidden = mineToo || tab === 'Discord'; // those have a search of their own
      document.body.classList.toggle('widened', on && !mineToo);
      const html = (here() && !mineToo ? (video && mine() ? (dock.filled ? btn('page', 'page', T('Siteyi göster')) : btn('fill', 'play', T('Sadece videoyu göster'))) : '') + (dock.filled || guest === 'Discord' ? '' : btn('back', 'back', T('Geri'))) + (video && !(guest && dock.loading) ? btn('pip', 'pip', T('Oyunun üstünde küçük pencerede izle'), T('Oyunda izle')) : '') : '') + (guest ? btn('window', 'out', T('Kendi penceresinde aç')) : tab === 'Discord' ? '' : btn('out', 'out', T('Tarayıcında aç'))) + btn('close', 'x', T('Kapat'));
      if (html !== drawn) { const f = el.contains(document.activeElement) && document.activeElement.dataset.i; acts.innerHTML = drawn = html; if (f) { const n = $(`[data-i="${f}"]`, acts); if (n) n.focus({ preventScroll: true }); } }
      $(':scope>span', hole).textContent = here() ? T`${tab === 'Web' ? T('Sayfa') : tab} açılıyor` : ''; el.classList.toggle('busy', !mineToo && here() && !!dock.loading);
      const s = accounts && accounts.services.find(s => s.name === tab), ask = !mineToo && here() && s && !s.signed && !guest && !dock.filled && !/accounts\.|\/login/.test(dock.url || '');
      if (hint.hidden === !!ask || (ask && hint.dataset.n !== tab)) { hint.hidden = !ask; hint.dataset.n = tab; if (ask) hint.innerHTML = `<span>${T`${tab === 'Spotify' ? T('Çalma listelerin için') : tab === 'YouTube' ? T('Aboneliklerin için') : T('Takip ettiklerin için')} bir kez giriş yap, burada açık kalır.`}</span><button type="button" class="btn btn--sm" data-f data-i="login">${T`Giriş yap`}</button>`; }
      place();
    }
    const light = c => { const x = document.createElement('canvas').getContext('2d'); x.fillStyle = c; x.fillRect(0, 0, 1, 1); const [r, g, b] = x.getImageData(0, 0, 1, 1).data; return r * .3 + g * .59 + b * .11 > 128; };
    const paint = () => { const c = getComputedStyle(document.documentElement), v = n => c.getPropertyValue(n).trim(); AL.invoke('dock_paint', { colors: { bg: v('--bg'), field: v('--field'), line: v('--line'), text: v('--text'), soft: v('--soft'), accent: v('--accent'), on: v('--on-accent'), scheme: light(v('--bg')) ? 'light' : 'dark' } }).catch(e => console.error(e)); };
    const look = async () => { accounts = await AL.invoke('accounts').catch(() => accounts); if (on) draw(); };
    let timer;
    function show(want) {
      if (want === on) return; on = want; pbody.inert = on; clearInterval(timer);
      if (on) { el.hidden = false; moving = true; paint(); look(); timer = setInterval(() => { if (awake) look(); }, 4000); requestAnimationFrame(() => el.classList.add('in')); setTimeout(() => { moving = false; place(); }, AL.reduce ? 0 : 280); }
      else { place(); el.classList.remove('in'); setTimeout(() => { if (!on) el.hidden = true; }, AL.reduce ? 0 : 240); }
      document.body.classList.toggle('staged', on); if (!on) { native(false); document.body.classList.remove('widened', 'holed'); } o.changed(on);
    }
    /** Opens an address here. The frame comes at once, the page when it is ready. */
    async function open(url, name) {
      if (name === 'Spotify' && AL.spotWay(accounts = accounts || await AL.invoke('accounts').catch(() => null)) !== 'page') {
        if (here()) await AL.invoke('dock_do', { action: 'close' }).catch(() => {});
        dock = { label: '' }; tab = name; show(true); native(true); draw(); return;
      }
      native(false); if (name) tab = name; show(true); draw(); $(':scope>span', hole).textContent = T`${tab === 'Web' || !tab ? T('Sayfa') : tab} açılıyor`;
      if (here() && dock.site !== name && VIDEO.includes(dock.site)) await AL.invoke('media_do', { id: 'tab:' + dock.label, action: 'pause', value: null }).catch(() => {}); // two streams at once is only noise
      await AL.invoke('dock_open', { url, over: true });
    }
    el.addEventListener('click', async e => {
      const b = e.target.closest('button'); if (!b || b.disabled) return; const a = b.dataset.i;
      try {
        if (b.dataset.tab) { const t = TABS.find(t => t[0] === b.dataset.tab); if (spotBox.hidden ? dock.site === t[0] : t[0] === 'Spotify') return; AL.sound('tab'); await open(t[1], t[0]); if (t[0] === 'Spotify') o.spotify(); }
        else if (a === 'pip') { await AL.invoke('pop_open', { url: null, label: dock.label }); show(false); }
        else if (a === 'out') { await AL.invoke('outside_open', { url: here() && dock.url.startsWith('https:') ? dock.url : TABS.find(t => t[0] === tab)[1] }); if (here() && mine() && !dock.plain) await AL.invoke('media_do', { id: 'tab:' + dock.label, action: 'pause', value: null }).catch(() => {}); o.say(T('Tarayıcında açıldı.'), false); }
        else if (a === 'close') { AL.sound('back'); if (here() && spotBox.hidden) await AL.invoke('dock_do', { action: 'close' }); show(false); }
        else if (a === 'login') await AL.invoke('dock_open', { url: accounts.services.find(s => s.name === tab).login, over: true, own: true });
        else if (a) { await AL.invoke('dock_do', { action: a }); if (a === 'window') { show(false); o.hide(); } }
      } catch (x) { AL.sound('error'); o.say(x); }
    });
    $('.ifind', el).addEventListener('submit', async e => {
      e.preventDefault(); const q = input.value.trim(); if (!q) { input.focus(); return; } const t = TABS.find(t => t[0] === tab) || TABS.at(-1);
      try { await open(/^https?:\/\//.test(q) ? q : t[3](q), t[0]); input.value = ''; } catch (x) { AL.sound('error'); o.say(x); }
    });
    AL.on('dock', d => {
      const fresh = d.label !== dock.label || d.over !== dock.over; dock = d.over ? d : { label: '' };
      if (dock.label && fresh) { native(false); show(true); if (!d.guest) AL.invoke('media_choose', { id: d.plain ? 'own:' : 'tab:' + d.label }); }
      if (!dock.label && fresh && on && spotBox.hidden) show(false);
      draw();
    });
    AL.invoke('dock_state').then(d => { if (d.over) { dock = d; show(true); draw(); } }).catch(() => {});
    addEventListener('look', () => setTimeout(() => { if (on) paint(); }, 60));
    return {
      open, get on() { return on; },
      /** One step back; false = nothing was open here. */
      back() { if (!on) return false; if (spotBox.hidden || !spot.back()) $('[data-i=close]', acts).click(); return true; },
      /** The panel's song changed: a video that starts here fills its place by itself, once. */
      song: () => { if (!on) return; draw(); const s = song(); if (awake && here() && !dock.filled && VIDEO.includes(dock.site) && mine() && s.playing) AL.invoke('dock_do', { action: 'watch' }).catch(() => {}); },
      /** The overlay opened or closed: out of sight a video only goes on as sound. */
      wake: yes => { awake = yes; if (!spotBox.hidden) { if (yes) spot.open(); else spot.close(); } if (yes) { sent = ''; moving = true; setTimeout(() => { moving = false; place(); }, AL.reduce ? 0 : 280); look(); if (on) paint(); } else place(); }
    };
  };
})();
