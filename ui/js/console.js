/* Console mode: big screen, gamepad or keyboard. Games, music, programs, browser and the few settings worth having here. */
(async function () {
  const { $, $$, esc } = AL, TABS = ['games', 'music', 'apps', 'web', 'quick'];
  let prefs = await AL.invoke('get_prefs'), games = [], at = 0, tab = 'games', opening = null, playing = null;
  const save = async patch => { try { prefs = await AL.setPrefs(patch) || { ...prefs, ...patch }; } catch (e) { AL.toast(String(e)); } };

  // ---------- frame: everything is drawn for 1600 x 900 and scaled to the screen ----------
  const fit = () => { const k = innerHeight / 900; $('#scene').style.cssText = `zoom:${k};width:${innerWidth / k}px;height:900px`; document.documentElement.style.setProperty('--k', k); };
  addEventListener('resize', fit); fit();
  const HINTS = {
    pad: { games: [T('A|Başlat'), T('X|Seçenekler'), T('LB RB|Bölüm'), T('≡|Çıkış')], music: [T('A|Seç'), T('LB RB|Bölüm'), T('B|Oyunlar')], apps: [T('A|Aç'), T('X|Kaldır'), T('LB RB|Bölüm'), T('B|Oyunlar')], web: [T('A|Aç'), T('LB RB|Bölüm'), T('B|Oyunlar')], quick: [T('A|Seç'), T('LB RB|Bölüm'), T('B|Oyunlar')] },
    key: { games: [T('Enter|Başlat'), T('F2|Seçenekler'), T('PgUp PgDn|Bölüm'), T('Esc|Çıkış')], music: [T('Enter|Seç'), T('PgUp PgDn|Bölüm'), T('Esc|Oyunlar')], apps: [T('Enter|Aç'), T('F2|Kaldır'), T('PgUp PgDn|Bölüm'), T('Esc|Oyunlar')], web: [T('Enter|Aç'), T('PgUp PgDn|Bölüm'), T('Esc|Oyunlar')], quick: [T('Enter|Seç'), T('PgUp PgDn|Bölüm'), T('Esc|Oyunlar')] }
  };
  const hints = () => { const m = document.documentElement.dataset.input === 'pad' ? 'pad' : 'key'; $('#hints').innerHTML = HINTS[m][tab].map(h => { const [k, t] = h.split('|'); return `<span>${k.split(' ').map(x => `<kbd>${x}</kbd>`).join('')}${t}</span>`; }).join(''); };

  // ---------- games ----------
  const pics = new Map(), pic = (id, wide) => { const k = id + (wide ? '|w' : ''); if (!pics.has(k)) pics.set(k, AL.invoke('game_art', { id, wide }).catch(() => null)); return pics.get(k); };
  const initials = n => n.replace(/[^\p{L}\p{N} ]/gu, '').split(/\s+/).filter(Boolean).slice(0, 2).map(w => w[0]).join('').toLocaleUpperCase(LANG.code);
  const played = () => AL.store.get('played', {});
  let bgFor = '';
  async function backdrop(key, src) {
    bgFor = key; const url = await src; if (bgFor !== key) return;
    const box = $('#bg'), old = [...box.children], layer = document.createElement('div');
    if (url) layer.style.backgroundImage = `url("${url}")`; else if (key[0] === 'g') { layer.className = 'plain'; const icon = AL.lookIcon(LOOK.now); if (icon) layer.innerHTML = AL.pixelSVG(icon); }
    box.append(layer); requestAnimationFrame(() => requestAnimationFrame(() => layer.classList.add('in')));
    setTimeout(() => old.forEach(x => x.remove()), 600);
  }
  async function loadGames() {
    const p = played();
    games = (await AL.invoke('list_games')).filter(g => !g.hidden).sort((a, b) => (b.running - a.running) || (p[b.id] || 0) - (p[a.id] || 0) || a.name.localeCompare(b.name, LANG.code));
    const s = $('#s-games');
    if (!games.length) { s.innerHTML = `<div class="hero"><h1>${T`Henüz oyun yok`}</h1><p>${T`Steam, Epic, Riot, GOG ve Xbox klasörlerine bakıldı. Başka bir oyunu masaüstündeki Oyunlar sayfasından ekleyebilirsin.`}</p></div>`; return; }
    s.innerHTML = `<div class="hero"><p class="store" id="gStore"></p><h1 id="gName"></h1><div class="bar"><button type="button" class="btn btn--primary" data-f id="play">${T`Başlat`}</button><button type="button" class="btn" data-f id="opts">${T`Seçenekler`}</button></div></div>
      <div class="shelf" id="shelf">${games.map((g, i) => `<button type="button" class="tile" data-f data-game="${i}" aria-label="${esc(g.name)}"><i>${esc(initials(g.name))}</i>${g.running ? `<span class="on">${T`Açık`}</span>` : ''}</button>`).join('')}</div>
      <div class="frames" id="frames" aria-hidden="true">${games.map(() => '<i></i>').join('')}</div>`;
    $$('.tile', s).forEach(async b => { const src = await pic(games[+b.dataset.game].id, false); if (src) { const i = new Image(); i.alt = ''; i.src = src; $('i', b).replaceWith(i); } });
    pick(0);
  }
  function pick(i) {
    at = i; const g = games[i]; if (!g) return;
    $('#gName').textContent = g.name; $('#gStore').textContent = LANG.of(g.store) + (g.running ? T(', şu an açık') : ''); $('#play').textContent = g.running ? T('Oyuna dön') : T('Başlat');
    $$('.tile').forEach((b, n) => b.classList.toggle('now', n === i)); $$('#frames i').forEach((b, n) => { b.className = n === i ? 'now' : Math.abs(n - i) === 1 ? 'near' : ''; });
    if (tab === 'games') backdrop('g' + g.id, pic(g.id, true));
  }
  async function launch(g) {
    if (opening) return;
    opening = g; AL.sound('launch');
    const box = $('#launch'); box.innerHTML = `<div class="lbg"></div><div class="lin"><p>${g.running ? T('Oyuna dönülüyor') : T('Açılıyor')}</p><h1>${esc(g.name)}</h1><span class="lbar" aria-hidden="true"></span><p class="lmsg"></p><button type="button" class="btn" data-f id="unlaunch">${T`Konsola dön`}</button></div>`; box.hidden = false;
    pic(g.id, true).then(u => { if (u && opening === g) $('.lbg', box).style.backgroundImage = `url("${u}")`; });
    AL.store.set('played', { ...played(), [g.id]: Date.now() });
    $('#unlaunch').onclick = endLaunch; $('#unlaunch').focus({ preventScroll: true });
    const say = t => { if (opening === g) $('.lmsg', box).textContent = t; };
    await new Promise(r => setTimeout(r, AL.reduce ? 0 : 900));
    try { await AL.invoke('start_game', { id: g.id }); } catch (e) { AL.sound('error'); say(String(e)); box.classList.add('stuck'); return; }
    if (g.running) { setTimeout(endLaunch, 1500); return; }
    setTimeout(() => { if (opening === g && !playing) say(T`${g.store === 'Elle' ? T('Oyun') : g.store} hâlâ hazırlanıyor. Güncelleme varsa ya da bir şey soruyorsa biraz sürebilir.`); }, 20000);
  }
  function endLaunch() { opening = null; const b = $('#launch'); b.hidden = true; b.classList.remove('stuck', 'live'); b.replaceChildren(); nav.start(); }
  AL.on('live', e => {
    playing = e.on ? e : null; rest();
    if (e.on && opening) { $('#launch').classList.add('live'); $('#launch .lin p').textContent = T('Oyun açık'); $('#launch .lmsg').textContent = e.notes.join('. '); }
    if (!e.on) { if (opening) endLaunch(); loadGames().then(() => { if (tab === 'games') nav.start(); }); }
  });
  async function options(g) {
    const [d, all] = await Promise.all([AL.invoke('game_detail', { id: g.id }), AL.invoke('list_games')]), now = all.find(x => x.id === g.id) || g, n = Object.keys(now.session).length;
    const v = now.borderless == null ? 'follow' : now.borderless ? 'on' : 'off', box = document.createElement('dialog'); box.className = 'ask ask--wide';
    box.innerHTML = `<h2>${esc(g.name)}</h2>${d.guarded ? `<p>${T`Bu oyunda hile koruması var, penceresine dokunmuyoruz. Overlay için oyunun görüntü ayarından "Çerçevesiz" ya da "Borderless" seç.`}</p>`
      : `<p>${T`Çerçevesiz tam ekran`}</p><div class="pick pick--wide" role="group" aria-label="${T`Çerçevesiz tam ekran`}">${[['follow', T('Genel ayar')], ['on', T('Hep')], ['off', T('Hiç')]].map(([k, t]) => `<button type="button" data-b="${k}" aria-pressed="${k === v}">${t}</button>`).join('')}</div>`}
      <p>${n ? T`Oyun açılınca ${n} ayarlı profil devreye giriyor.` : T('Bu oyunun profili boş.')}</p><form method="dialog" class="bar"><button class="btn" value="edit">${T`Profili masaüstünde aç`}</button><button class="btn btn--primary" value="">${T`Tamam`}</button></form>`;
    $$('[data-b]', box).forEach(b => b.addEventListener('click', async () => { try { await AL.invoke('set_game', { id: g.id, borderless: b.dataset.b }); $$('[data-b]', box).forEach(x => x.setAttribute('aria-pressed', String(x === b))); AL.sound('ok'); } catch (e) { AL.toast(String(e)); } }));
    box.addEventListener('close', () => { box.remove(); if (box.returnValue === 'edit') leave('games/' + encodeURIComponent(g.id)); else nav.show($(`[data-game="${at}"]`), true); });
    document.body.append(box); box.showModal(); $('.btn--primary', box).focus();
  }

  // ---------- music ----------
  $('#s-music').innerHTML = `<div class="two"><div class="music music--big" id="player"></div><div class="side"><h2>${T`Ses`}</h2><div class="mixer" id="mixer"></div></div></div>`;
  let art = '';
  const spot = AL.spotIn($('#s-music .two'), [...$('#s-music .two').children], { login: () => AL.invoke('web_open', { url: 'https://accounts.spotify.com/login?continue=https%3A%2F%2Fopen.spotify.com%2F', big: true, own: true }).catch(e => AL.toast(String(e))) });
  AL.music($('#player'), { big: true, spot: () => spot.open(), onSong: p => { const t = p ? p.title : ''; if ($('#song').textContent !== t) $('#song').textContent = t; } });
  AL.mixer($('#mixer'));
  new MutationObserver(() => { const i = $('#player .art img'); art = i ? i.src : ''; if (tab === 'music') backdrop('m' + art.length + art.slice(-40), art); }).observe($('#player .art'), { childList: true });

  // ---------- programs ----------
  function drawApps() {
    $('#s-apps').innerHTML = `<h1>${T`Uygulamalar`}</h1><div class="apps">${prefs.pins.map(p => `<button type="button" class="app" data-f data-app="${esc(p.id)}"><i data-icon="${esc(p.id)}">${esc(p.name[0])}</i><span>${esc(p.name)}</span></button>`).join('')}<button type="button" class="app app--add" data-f id="addApp"><i><svg viewBox="0 0 24 24" aria-hidden="true"><path d="M12 5v14M5 12h14"/></svg></i><span>${T`Uygulama ekle`}</span></button></div>${prefs.pins.length ? '' : `<p class="muted">${T`Discord, OBS, emülatör… Bilgisayarında ne varsa buraya koyabilirsin.`}</p>`}`;
    AL.icons($('#s-apps'));
  }
  async function chooseApps() {
    const box = document.createElement('dialog'); box.className = 'ask ask--wide ask--apps';
    box.innerHTML = `<h2>${T`Uygulama ekle`}</h2><input type="text" id="appQ" placeholder="${T`Uygulama ara`}" aria-label="${T`Uygulama ara`}" spellcheck="false"><div class="applist scroller"><p class="muted">${T`Uygulamalar aranıyor…`}</p></div><form method="dialog" class="bar"><button class="btn btn--primary" value="">${T`Tamam`}</button></form>`;
    document.body.append(box); box.showModal();
    const all = await AL.apps(true);
    const draw = () => { const q = $('#appQ', box).value.trim().toLocaleLowerCase(LANG.code), l = all.filter(a => a.name.toLocaleLowerCase(LANG.code).includes(q)); $('.applist', box).innerHTML = l.length ? l.map(a => `<button type="button" data-pin="${esc(a.id)}" aria-pressed="${prefs.pins.some(p => p.id === a.id)}"><i data-icon="${esc(a.id)}">${esc(a.name[0])}</i><span>${esc(a.name)}</span></button>`).join('') : `<p class="muted">${T`Bu isimde bir uygulama yok.`}</p>`; see.disconnect(); $$('[data-pin]', box).forEach(b => see.observe(b)); };
    // Icons are read from disk one by one, so only for the rows in view.
    const see = new IntersectionObserver(es => es.forEach(async e => { if (!e.isIntersecting) return; see.unobserve(e.target); const src = await AL.icon(e.target.dataset.pin); if (src) { const i = new Image(); i.alt = ''; i.src = src; $('i', e.target).replaceChildren(i); } }), { root: $('.applist', box) });
    $('#appQ', box).addEventListener('input', draw); draw(); $('#appQ', box).focus();
    box.addEventListener('click', async e => { const b = e.target.closest('[data-pin]'); if (!b) return; const id = b.dataset.pin, has = prefs.pins.some(p => p.id === id); await save({ pins: has ? prefs.pins.filter(p => p.id !== id) : [...prefs.pins, { id, name: $('span', b).textContent }] }); b.setAttribute('aria-pressed', String(!has)); AL.sound('ok'); });
    box.addEventListener('close', () => { see.disconnect(); box.remove(); drawApps(); nav.show($('#addApp'), true); });
  }

  // ---------- browser ----------
  const SITES = [['Spotify', 'https://open.spotify.com/'], ['YouTube Music', 'https://music.youtube.com/'], ['YouTube', 'https://www.youtube.com/'], ['Kick', 'https://kick.com/'], ['Twitch', 'https://www.twitch.tv/'], ['Discord', 'https://discord.com/app'], ['Reddit', 'https://www.reddit.com/'], ['Google', 'https://www.google.com/']];
  const drawWeb = () => {
    $('#s-web').innerHTML = `<h1>${T`Tarayıcı`}</h1><form class="go" id="goto"><input type="text" data-f id="url" placeholder="${T`Adres yaz ya da ara`}" aria-label="${T`Adres ya da arama`}" spellcheck="false" autocomplete="off"><button class="btn btn--primary" data-f>${T`Git`}</button></form>
      <div class="sites">${SITES.map(([n, u]) => `<button type="button" class="site" data-f data-site="${u}">${AL.face(n)}${n}</button>`).join('')}</div>
      <ul class="rows quick"><li><div><h3>${T`Reklamları engelle`}</h3><p>${T`uBlock Origin Lite ile. Reklam engelleyen hesapları kapattığı için Spotify'da kapalı kalır.`}</p></div>${AL.sw(T('Reklamları engelle'), prefs.blockAds, 'data-f data-pref="blockAds"')}</li>
      <li><div><h3>${T`Girişler`}</h3><p>${T`Google ve Spotify hesabına sitelerin kendi sayfasında girersin, şifreni biz görmeyiz.`}</p></div><button type="button" class="btn btn--sm" data-f id="forget">${T`Tüm hesaplardan çık`}</button></li></ul>`;
  };
  const web = async url => { AL.sound('ok'); if (url.startsWith('https://open.spotify.com')) { go('music', true); if (await spot.open()) return nav.start(); go('web', true); } try { await AL.invoke('web_open', { url, big: true }); } catch (e) { AL.sound('error'); AL.toast(String(e)); } };

  // ---------- quick settings ----------
  const drawQuick = () => {
    const row = (t, p, c) => `<li><div><h3>${t}</h3>${p ? `<p>${p}</p>` : ''}</div>${c}</li>`, sw = (k, t) => AL.sw(t, prefs[k], `data-f data-pref="${k}"`);
    $('#s-quick').innerHTML = `<div class="two"><div><h1>${T`Ayarlar`}</h1><ul class="rows quick">
      ${row('RAM', '<span id="ram"></span>', `<button type="button" class="btn btn--sm" data-f id="empty">${T`RAM'i boşalt`}</button>`)}
      ${row(T('Çerçevesiz tam ekran'), T('Overlay\'in oyunun üstünde görünmesi için. Hile korumalı oyunlara dokunulmaz.'), `<div class="pick" role="group" aria-label="${T`Çerçevesiz tam ekran`}">${[['all', T('Tüm oyunlar')], ['off', T('Kapalı')]].map(([k, t]) => `<button type="button" data-f data-bl="${k}" aria-pressed="${prefs.borderless === k}">${t}</button>`).join('')}</div>`)}
      ${row(T('Oyun içi overlay'), T`${esc(prefs.overlayKey.split('+').map(k => k[0].toUpperCase() + k.slice(1)).join(' + '))} ya da gamepad'de View + Menu`, sw('overlay', T('Oyun içi overlay')))}
      ${row(T('Köşe göstergesi'), T('Oyundayken ping, RAM ve saat'), sw('hud', T('Köşe göstergesi')))}
      ${row(T('Oyun kapanınca konsola dön'), '', sw('consoleBack', T('Oyun kapanınca konsola dön')))}
      ${row(T('Uygulama konsolda açılsın'), '', sw('consoleStart', T('Uygulama konsolda açılsın')))}</ul></div>
      <div class="side"><h2>${T`Tema`}</h2><div class="picker"></div><h2>${T`Konsol sesleri`}</h2><ul class="rows quick">${row(T('Ses efektleri'), '', sw('consoleSounds', T('Ses efektleri')))}${row(T('Sesleri yumuşat'), '', sw('gentle', T('Sesleri yumuşat')))}</ul><label class="vol"><span class="sr">${T`Ses düzeyi`}</span><input type="range" data-f min="0" max="100" step="5" id="vol" value="${prefs.volume}" style="--p:${prefs.volume}%"></label>
      <div class="bar"><button type="button" class="btn" data-f id="full">${T`Tüm ayarlar`}</button><button type="button" class="btn btn--primary" data-f id="exit">${T`Masaüstüne dön`}</button></div></div></div>`;
    const box = $('#s-quick .picker'); box.innerHTML = AL.pickerHTML(); mark();
    AL.invoke('ram_status').then(m => { $('#ram').textContent = T`%${m.load} dolu, ${AL.mb(m.availableMb)} boş`; }).catch(() => {});
  };
  const mark = () => $$('#s-quick .picker button').forEach(b => { b.dataset.f = ''; });

  // ---------- moving about ----------
  function go(name, quiet) {
    if (name === tab && !quiet) return;
    if (name !== 'music') spot.out(); tab = name; if (!quiet) AL.sound('tab');
    TABS.forEach(t => { $('#s-' + t).hidden = t !== name; const b = $(`[data-tab=${t}]`); t === name ? b.setAttribute('aria-current', 'page') : b.removeAttribute('aria-current'); });
    if (name === 'apps') drawApps(); if (name === 'web') drawWeb(); if (name === 'quick') drawQuick();
    const g = games[at]; name === 'games' && g ? backdrop('g' + g.id, pic(g.id, true)) : name === 'music' ? backdrop('m' + art.length + art.slice(-40), art) : backdrop('', null);
    document.body.dataset.page = name; hints(); if (!quiet) nav.start();
  }
  const first = () => spot.on ? $$('.sp-box .sp :is([data-do=toggle],.sp-find input,[data-f])').find(e => e.offsetWidth) : tab === 'games' ? $(`[data-game="${at}"]`) : tab === 'music' ? ($('#player').classList.contains('empty-now') ? $('#player [data-src]') : $('#player [data-do=toggle]')) : $('[data-f]', $('#s-' + tab));
  // While a game is in front nobody looks at this screen, so it reads nothing.
  const rest = () => { AL.paused = !!playing && !document.hasFocus(); };
  addEventListener('focus', rest); addEventListener('blur', rest);
  let leaving = false;
  async function leave(goto) {
    if (leaving) return; leaving = true; AL.sound('close');
    if (goto) AL.store.set('goto', goto + '|' + Date.now());
    document.body.classList.add('leaving'); await new Promise(r => setTimeout(r, AL.reduce ? 0 : 520));
    AL.invoke('console_close');
  }
  const nav = AL.nav({
    scope: () => opening ? $('#launch') : $('#scene'), first: () => opening ? $('#unlaunch') : first(), mode: hints,
    busy: () => { if (document.body.classList.contains('booting')) { AL.skipIntro && AL.skipIntro(); return true; } return leaving; },
    back: () => { if (opening) { AL.sound('back'); endLaunch(); } else if (tab === 'music' && spot.on) { AL.sound('back'); spot.back(); nav.start(); } else if (tab !== 'games') { AL.sound('back'); go('games', true); nav.start(); } else menu(); },
    menu: () => menu(), tab: d => { if (!opening) go(TABS[(TABS.indexOf(tab) + d + TABS.length) % TABS.length]); },
    option: () => { if (opening) return; const e = document.activeElement; if (tab === 'games' && games[at]) options(games[at]); else if (e && e.dataset.app) { save({ pins: prefs.pins.filter(p => p.id !== e.dataset.app) }).then(() => { AL.sound('back'); drawApps(); nav.start(); }); } },
    letter: k => { if (tab !== 'games' || opening) return; const l = k.toLocaleLowerCase(LANG.code); for (let i = 1; i <= games.length; i++) { const n = (at + i) % games.length; if (games[n].name.toLocaleLowerCase(LANG.code).startsWith(l)) return nav.show($(`[data-game="${n}"]`)); } }
  });
  async function menu() { if (await AL.ask(T('Konsoldan çıkılsın mı?'), playing ? T('Oyunun açık kalır.') : T('Çalan müzik devam eder.'), T('Masaüstüne dön'))) leave(); else nav.start(); }

  document.addEventListener('focusin', e => { const b = e.target.closest('[data-game]'); if (b && +b.dataset.game !== at) pick(+b.dataset.game); });
  document.addEventListener('click', async e => {
    const b = e.target.closest('button'); if (!b || b.disabled) return;
    const d = b.dataset;
    if (d.tab) go(d.tab);
    else if (d.game) { // with the mouse the first click chooses, the second starts
      const same = +d.game === at || document.documentElement.dataset.input !== 'mouse'; if (b !== document.activeElement) nav.show(b, true); pick(+d.game); if (same) launch(games[at]);
    }
    else if (b.id === 'play') launch(games[at]); else if (b.id === 'opts') options(games[at]);
    else if (b.id === 'addApp') chooseApps();
    else if (d.app) { AL.sound('ok'); try { await AL.invoke('launch_app', { id: d.app }); } catch (x) { AL.sound('error'); AL.toast(String(x)); } }
    else if (d.site) web(d.site);
    else if (d.pref) { const on = b.getAttribute('aria-checked') !== 'true'; b.setAttribute('aria-checked', String(on)); await save({ [d.pref]: on }); if (d.pref === 'overlay') AL.invoke('hotkeys', { reload: true }); AL.sound('ok'); }
    else if (d.bl) { await save({ borderless: d.bl }); $$('[data-bl]').forEach(x => x.setAttribute('aria-pressed', String(x === b))); AL.sound('ok'); }
    else if (b.id === 'forget') { if (await AL.ask(T('Tüm hesaplardan çıkılsın mı?'), T('Tarayıcıdaki girişler, çerezler ve geçmiş silinir. Geri alınamaz.'), T('Çık ve sil'))) try { await AL.invoke('web_forget'); AL.toast(T('Tarayıcı sıfırlandı')); } catch (x) { AL.toast(String(x)); } }
    else if (b.id === 'empty') { b.disabled = true; $('#ram').textContent = T('Boşaltılıyor, iki kez ölçüyoruz…'); try { const r = await AL.invoke('ram_empty'); $('#ram').textContent = r.freedMb > 0 ? T`${AL.mb(r.freedMb)} açıldı` : T('Açılacak yer yokmuş'); AL.sound('ok'); } catch (x) { $('#ram').textContent = String(x); } b.disabled = false; b.focus(); }
    else if (b.id === 'full') leave('settings'); else if (b.id === 'exit') leave();
  });
  document.addEventListener('submit', e => { if (e.target.id === 'goto') { e.preventDefault(); const v = $('#url').value.trim(); if (v) web(v); else $('#url').focus(); } });
  document.addEventListener('input', e => { if (e.target.id === 'vol') { e.target.style.setProperty('--p', e.target.value + '%'); clearTimeout(volT); const v = +e.target.value; volT = setTimeout(async () => { await save({ volume: v }); AL.sound('ok'); }, 150); } });
  let volT;
  AL.on('prefs', p => { prefs = p; }); AL.on('leave', () => leave());
  AL.onLook(() => { if (tab === 'quick') { const f = document.activeElement && document.activeElement.dataset.look; $('#s-quick .picker').innerHTML = AL.pickerHTML(); mark(); const n = $$('#s-quick [data-look]').find(x => x.dataset.look === f) || $('#s-quick [data-look]'); n.focus({ preventScroll: true }); } AL.showMark(); });

  // ---------- clock, ping, battery ----------
  const clock = () => { $('#clock').textContent = new Date().toLocaleTimeString(LANG.locale, { hour: '2-digit', minute: '2-digit' }); };
  const pulse = async () => { if (document.hidden || AL.paused) return; try { const p = await AL.invoke('pulse'); $('#ping').textContent = p.ping == null ? T('İnternet yok') : `${Math.round(p.ping)} ms`; $('#bat').textContent = p.battery == null ? '' : T`%${p.battery} pil`; } catch (e) {} };
  clock(); setInterval(clock, 5000); pulse(); setInterval(pulse, 10000);

  // ---------- start ----------
  AL.showMark(); go('games', true);
  const list = loadGames();
  await AL.invoke('console_ready'); // the window appears now, black, and the opening plays
  await Promise.all([AL.intro(), list]); nav.start(); hints(); AL.invoke('spot_warm').catch(() => {});
  await AL.askBorderless(); nav.start();
})();
