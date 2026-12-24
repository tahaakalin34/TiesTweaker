/* Oyunlar: every installed game, and one profile per game. */
(function () {
  const { $, $$, esc } = AL;
  const link = g => '#games/' + encodeURIComponent(g.id);
  const PRESETS = {
    fast: [T('Rekabetçi'), { game_mode: true, bg_recording: true, power_plan: true, mouse_accel: true, sticky_keys: true, guide_button: true }],
    cool: [T('Serin ve sessiz'), { game_mode: true, bg_recording: true, power_plan: false }],
    none: [T('Hepsine dokunma'), {}]
  };
  const ghz = v => AL.num(v / 1000, 1) + ' GHz', coolKey = s => Object.keys(s).find(k => k.startsWith('cool=')) || '';
  const badges = g => `${g.active ? `<span class="badge badge--on">${T`Profil devrede`}</span>` : g.running ? `<span class="badge badge--on">${T`Açık`}</span>` : ''}${Object.keys(g.session).length && !g.active ? `<span class="badge">${T`${Object.keys(g.session).length} ayarlı profil`}</span>` : ''}`;

  const seen = new Map();
  const initials = n => n.replace(/[^\p{L}\p{N} ]/gu, '').split(/\s+/).filter(Boolean).slice(0, 2).map(w => w[0]).join('').toLocaleUpperCase(LANG.code);
  const cover = g => `<span class="cover" data-art="${esc(g.id)}" aria-hidden="true"><i>${esc(initials(g.name))}</i></span>`;
  /** Fills in the pictures after the page is up. Games without one keep their initials. */
  function art(main) {
    $$('[data-art]', main).forEach(async box => {
      const key = box.dataset.art + (box.dataset.wide || '');
      if (!seen.has(key)) seen.set(key, AL.invoke('game_art', { id: box.dataset.art, wide: !!box.dataset.wide }).catch(() => null));
      const src = await seen.get(key);
      if (src) { const i = new Image(); i.alt = ''; i.src = src; box.replaceChildren(i); box.classList.add('has-art'); } else if (box.dataset.wide) box.remove();
    });
  }

  async function play(id, fail) {
    fail(''); const g = AL.store.get('played', {}); AL.store.set('played', { ...g, [id]: Date.now() });
    try { await AL.invoke('start_game', { id }); AL.toast(T('Oyun açılıyor')); } catch (x) { fail(String(x)); }
  }

  async function list(main) {
    const all = await AL.invoke('list_games');
    let showHidden = false, q = '';
    main.innerHTML = `<h1>${T`Oyunlar`}</h1><p class="intro">${T`Her oyunun kendi ayarları olsun. Oyun açılınca profili devreye girer, kapanınca her şey eski hâline döner.`}</p>
      <div class="bar"><input type="search" id="q" placeholder="${T`Oyun ara`}" aria-label="${T`Oyun ara`}"><button class="btn" id="add">${T`Oyun ekle`}</button><div class="pick" role="group" aria-label="${T`Oyunların görünümü`}">${[['cover', T('Kapak')], ['list', T('Kompakt')]].map(([v, n]) => `<button type="button" data-view="${v}" aria-pressed="${AL.general().gamesView === v}">${n}</button>`).join('')}</div></div><p class="msg msg--bad" role="status"></p><div id="list"></div>`;
    $('#list', main).addEventListener('click', e => { const b = e.target.closest('[data-start]'); if (b) play(b.dataset.start, x => { $('.msg', main).textContent = x; }); });
    const draw = () => {
      const hidden = all.filter(g => g.hidden).length;
      const shown = all.filter(g => (showHidden || !g.hidden) && g.name.toLocaleLowerCase(LANG.code).includes(q)).sort((a, b) => (b.running - a.running) || (Object.keys(b.session).length > 0) - (Object.keys(a.session).length > 0));
      $('#list', main).innerHTML = (shown.length ? `<ul class="games${AL.general().gamesView === 'list' ? ' games--list' : ''}">${shown.map(g => `<li><a href="${esc(link(g))}">${cover(g)}<b>${esc(g.name)}</b><span class="muted">${esc(LANG.of(g.store))}</span><span class="tags">${badges(g)}</span></a><button type="button" class="go-play" data-start="${esc(g.id)}" aria-label="${T`${esc(g.name)} oyununu ${g.running ? T('öne getir') : T('başlat')}`}"><svg viewBox="0 0 24 24" aria-hidden="true"><path d="M7 4.500v15L19.500 12z"/></svg></button></li>`).join('')}</ul>`
        : `<div class="card empty">${q ? T('Bu isimde bir oyun yok.') : T('Oyun bulunamadı. Steam, Epic, Riot, GOG ve Xbox klasörlerine bakıldı. Listede olmayan oyunu "Oyun ekle" ile seç.')}</div>`)
        + (hidden ? `<button class="btn btn--sm" id="hid">${showHidden ? T('Gizlileri sakla') : T`Gizli oyunlar (${hidden})`}</button>` : '');
      art(main);
      const h = $('#hid', main); if (h) h.onclick = () => { showHidden = !showHidden; draw(); };
    };
    draw();
    $('#q', main).addEventListener('input', e => { q = e.target.value.trim().toLocaleLowerCase(LANG.code); draw(); });
    $$('[data-view]', main).forEach(b => b.addEventListener('click', () => { AL.store.set('general', { ...AL.general(), gamesView: b.dataset.view }); $$('[data-view]', main).forEach(x => x.setAttribute('aria-pressed', String(x === b))); draw(); }));
    $('#add', main).addEventListener('click', async e => {
      e.target.disabled = true;
      try { const id = await AL.findGame(all); if (id) location.hash = link({ id }); } catch (x) { $('.msg', main).textContent = String(x); }
      e.target.disabled = false;
    });
  }

  async function detail(main, id) {
    const g = (await AL.invoke('list_games')).find(x => x.id === id);
    if (!g) { main.innerHTML = `<h1>${T`Oyun bulunamadı`}</h1><p class="intro">${T`Kaldırılmış olabilir.`}</p><a class="btn" href="#games">${T`Oyunlara dön`}</a>`; return; }
    const [d, prefs, hw] = await Promise.all([AL.invoke('game_detail', { id }), AL.invoke('get_prefs'), AL.invoke('hardware').catch(() => null)]);
    const fits = {};
    if (hw) hw.tips.forEach(t => { if (t.tweak) fits[t.tweak] = t.want; });
    const presets = { ...(hw && { fit: [T('Modeline göre'), fits] }), ...PRESETS, cool: [PRESETS.cool[0], { ...PRESETS.cool[1], ...(d.laptop && { 'cool=3500': true }) }], fast: [PRESETS.fast[0], { ...PRESETS.fast[1], power_plan: !(hw && hw.cpu.splitX3d) }] };
    const short = p => g.dir && p.toLowerCase().startsWith(g.dir.toLowerCase()) ? p.slice(g.dir.length + 1) : p;
    const state = t => t.id in g.session ? (g.session[t.id] ? 'on' : 'off') : 'keep';
    main.innerHTML = `<div class="banner" data-art="${esc(g.id)}" data-wide="1"></div><a class="back" href="#games">${T`Oyunlar`}</a><h1>${esc(g.name)}</h1><p class="tags">${badges(g)}<span class="badge">${esc(LANG.of(g.store))}</span></p>
      <div class="bar"><button type="button" class="btn btn--primary" id="start">${g.running ? T('Oyuna dön') : T('Oyunu başlat')}</button></div>
      <p class="msg msg--bad" role="status" id="err"></p>
      <section class="rack"><h2>${T`Bu oyuna özel`}</h2><p>${T`Kalıcıdır, sadece bu oyunu etkiler. Oyunu yeniden başlatınca geçerli olur.`}</p>
        <ul class="rows">${d.switches.map(t => `<li><div><h3>${esc(t.title)}</h3><p>${esc(t.what)}</p><p><b>${T('Bedeli:')}</b> ${esc(t.cost)}</p></div>${AL.sw(t.title, t.on, `data-perm="${esc(t.id)}"`)}</li>`).join('')}</ul></section>
      <section class="rack"><h2>${T`Oyun açıkken`}</h2><p>${T`Oyun açılınca uygulanır, kapanınca geri alınır.`}${prefs.autoGames ? (prefs.closeToTray ? '' : ` ${T`Bunun için Ties Tweaker açık olmalı.`} <a href="#settings/general">${T`Pencereyi kapatınca da çalışsın`}</a>`) : ` <a href="#settings/games">${T`Otomatik oyun modu kapalı, aç`}</a>`}</p>
        <div class="bar">${Object.entries(presets).map(([k, p]) => `<button class="btn btn--sm" data-preset="${k}">${p[0]}</button>`).join('')}</div>
        <ul class="rows">${d.session.map(t => `<li><div><h3>${esc(t.title)}</h3><p>${T`Genel ayarın: ${t.on ? T('devrede') : T('boşta')}`}</p></div><div class="pick" role="group" aria-label="${esc(t.title)}">${[['keep', T('Dokunma')], ['on', T('Devrede')], ['off', T('Boşta')]].map(([v, n]) => `<button type="button" data-ses="${t.id}" data-v="${v}" aria-pressed="${state(t) === v}"${t.on == null ? ' disabled' : ''}>${n}</button>`).join('')}</div></li>`).join('')}
        ${d.laptop ? `<li><div><h3>${T`Serin mod`}</h3><p>${T`Oyun açıkken işlemcinin en yüksek hızı. Isı ve fan düşer, işlemciye bağlı oyunda FPS de düşer.`}</p></div><div class="pick" role="group" aria-label="${T`Serin mod`}">${[['', T('Dokunma')], ...d.cool.map(([v]) => [`cool=${v}`, ghz(v)])].map(([k, n]) => `<button type="button" data-coolkey="${k}" aria-pressed="${coolKey(g.session) === k}">${n}</button>`).join('')}</div></li>` : ''}
        ${d.cores ? `<li><div><h3>${T`Hızlı çekirdeklerde tut`}</h3><p>${d.guarded ? T('Bu oyunda hile koruması var, çekirdeklerine dokunmuyoruz.') : T`İşlemcinin ${d.cores[1]} iş parçacığından ${d.cores[0]} tanesi oyuna daha uygun. Windows çoğu oyunda doğru seçer. Bazılarında kazandırır, bazılarında kaybettirir.`}</p>${d.guarded ? '' : `<p class="tags"><span class="badge">${T`Riskli raf`}</span></p>`}<p class="tested" id="coreNote" hidden></p></div>${d.guarded ? '' : AL.sw(T('Hızlı çekirdeklerde tut'), g.cores, 'id="cores"')}</li>` : ''}</ul></section>
      <div id="trials"></div>
      ${d.nvidia.length || d.nvidiaProblem ? `<section class="rack"><h2>${T`NVIDIA ayarları`}</h2><p>${T`Sürücünün bu oyun için tuttuğu profil. Oyunu yeniden başlatınca geçerli olur. NVIDIA düşük gecikme modunu başka programlara açmıyor, onu kendi panelinden seçersin.`}</p>${d.nvidiaProblem ? `<p class="msg msg--bad">${esc(d.nvidiaProblem)}</p>` : ''}<ul class="rows" id="nv"></ul></section>` : ''}
      <section class="rack"><h2>${T`Pencere`}</h2><p>${T`Overlay'in oyunun üstünde görünmesi için.`}</p><ul class="rows"><li><div><h3>${T`Çerçevesiz tam ekran`}</h3><p>${d.guarded ? T('Bu oyunda hile koruması var, penceresine dokunmuyoruz. Oyunun görüntü ayarından "Çerçevesiz" ya da "Borderless" seç.') : `${T`Genel ayarın: ${{ all: T('tüm oyunlarda açık'), off: T('kapalı'), ask: T('henüz seçilmedi') }[prefs.borderless]}`}`}</p></div>${d.guarded ? '' : `<div class="pick" role="group" aria-label="${T`Çerçevesiz tam ekran`}">${[['follow', T('Genel ayar')], ['on', T('Hep')], ['off', T('Hiç')]].map(([v, n]) => `<button type="button" data-frame="${v}" aria-pressed="${v === (g.borderless == null ? 'follow' : g.borderless ? 'on' : 'off')}">${n}</button>`).join('')}</div>`}</li></ul></section>
      <section class="rack"><h2>${T`Ses profili`}</h2><p>${T`Oyun açılınca programların sesi buna geçer, kapanınca eski hâline döner. Oyun sırasında elle değiştirdiğine dokunmaz.`}</p><div id="mix"></div></section>
      <section class="rack"><h2>${T`Dosya ve ölçüm`}</h2><ul class="rows">
        <li><div><h3>${T`Oyunun dosyası`}</h3><p>${T`Yanlış dosya seçiliyse kalıcı ayarlar işe yaramaz.`}</p></div>${d.exes.length > 1 ? `<select id="exe" aria-label="${T`Oyunun dosyası`}">${d.exes.map(x => `<option value="${esc(x)}"${x === g.exe ? ' selected' : ''}>${esc(short(x))}</option>`).join('')}</select>` : `<code>${esc(short(g.exe))}</code>`}</li>
        <li><div><h3>${T`FPS ölç`}</h3><p>${T`Ayarların bu oyunda işe yarayıp yaramadığını gör.`}</p></div><a class="btn btn--sm" href="#proof/${encodeURIComponent(g.id)}">${T`Kanıt Makinesi`}</a></li>
        <li><div><h3>${T`Seans fişleri`}</h3><p>${T`Süre, FPS ve arkada çalışanlar, seans seans.`}</p></div><a class="btn btn--sm" href="#sessions/${encodeURIComponent(g.id)}">${T`Fişleri aç`}</a></li>
        <li><div><h3>${g.manual ? T('Listeden çıkar') : T('Listede gizle')}</h3><p>${g.manual ? T('Profili de silinir. Oyunun kendisine dokunmaz.') : T('Profil çalışmaya devam eder.')}</p></div><button class="btn btn--sm" id="hide">${g.manual ? T('Çıkar') : g.hidden ? T('Göster') : T('Gizle')}</button></li></ul></section>`;

    art(main);
    AL.mix($('#mix', main), g.sounds || {}, sounds => AL.invoke('set_sounds', { id, sounds }), T('Bu oyuna özel ses yok. Discord\'u aç, müziği kıs gibi ayarları buraya ekle.'));
    const fail = x => { $('#err', main).textContent = x ? String(x) : ''; if (x) $('#err', main).scrollIntoView({ block: 'center' }); };
    $$('[data-perm]', main).forEach(b => b.addEventListener('click', async () => {
      if (b.disabled) return;
      b.disabled = true; fail();
      try { await AL.invoke('set_game_tweak', { gameId: g.id, id: b.dataset.perm, on: b.getAttribute('aria-checked') !== 'true' }); } catch (x) { fail(x); }
      const now = (await AL.invoke('game_detail', { id })).switches.find(t => t.id === b.dataset.perm);
      b.setAttribute('aria-checked', String(now && now.on === true)); b.disabled = false;
    }));
    const nvName = v => v.id.split('@')[0];
    function nv() {
      const smart = d.hz > 60 ? Math.round(d.hz - d.hz * d.hz / 3600) : 0;
      $('#nv', main).innerHTML = d.nvidia.map(v => {
        const fps = nvName(v) === 'nv_fps', list = fps ? [[60, '60'], ...(smart && d.vrr ? [[smart, T`Akıllı ${smart}`]] : []), ...(d.hz > 60 ? [[d.hz, String(d.hz)]] : [])] : v.choices, own = v.value != null && !list.some(c => c[0] === v.value);
        return `<li><div><h3>${esc(v.title)}</h3><p>${esc(v.what)}${fps && smart && d.vrr ? ` ${T`Akıllı, G-SYNC'in rahat çalıştığı sınırdır.`}` : ''}</p><p><b>${T('Bedeli:')}</b> ${esc(v.cost)}</p></div><div class="dial"><div class="pick" role="group" aria-label="${esc(v.title)}">${[[null, fps ? T('Sınır yok') : T('Varsayılan')], ...list].map(([x, n]) => `<button type="button" data-nv="${esc(v.id)}" data-v="${x ?? ''}" aria-pressed="${v.value === x}">${esc(n)}</button>`).join('')}${own && !fps ? `<button type="button" aria-pressed="true" disabled>${T`Özel`}</button>` : ''}</div>${fps ? `<input type="number" id="nvfps" min="20" max="1000" step="1" placeholder="${T`Kendin yaz`}" aria-label="${T`FPS sınırı, kendin yaz`}" value="${own ? v.value : ''}">` : ''}</div></li>`; }).join('');
      const put = async (id, value) => {
        const v = d.nvidia.find(v => v.id === id), was = v.value; fail(); v.value = value; nv(); $('#nv', main).inert = true; // the driver takes a moment
        try { v.value = await AL.invoke('set_dial', { id, value }); } catch (x) { v.value = was; fail(x); }
        $('#nv', main).inert = false; nv();
      };
      $$('[data-nv]', main).forEach(b => b.addEventListener('click', () => put(b.dataset.nv, b.dataset.v === '' ? null : +b.dataset.v).then(() => { const again = $$('[data-nv]', main).find(x => x.dataset.nv === b.dataset.nv && x.dataset.v === b.dataset.v); if (again) again.focus({ preventScroll: true }); })));
      const own = $('#nvfps', main); if (own) own.addEventListener('change', () => { const n = Math.round(+own.value); put(d.nvidia.find(v => nvName(v) === 'nv_fps').id, own.value === '' ? null : n); });
    }
    if (d.nvidia.length) nv();
    const coreId = `cores@${g.id}`, coreNote = async trials => { const p = $('#coreNote', main), b = $('#cores', main), note = AL.trialNote(trials.find(t => t.id === coreId && t.kept != null)); if (!p) return; p.textContent = note; p.hidden = !note; const now = (await AL.invoke('list_games')).find(x => x.id === id); if (now && b) { g.cores = now.cores; b.setAttribute('aria-checked', String(now.cores)); } };
    await AL.trials($('#trials', main), T('Çekirdek testi'), t => t.id === coreId, coreNote);
    const coreSw = $('#cores', main);
    if (coreSw) coreSw.addEventListener('click', async () => {
      const want = !g.cores; fail();
      if (want && !await AL.risky({ id: coreId, title: T('Hızlı çekirdeklerde tut'), cost: T('Bazı oyunlar bütün çekirdekleri isteyince yavaşlar.') }, g.id)) return;
      try { await AL.invoke('set_cores', { id, on: want }); g.cores = want; } catch (x) { fail(x); }
      coreSw.setAttribute('aria-checked', String(g.cores));
    });
    let last = Promise.resolve();
    async function save(session) {
      fail(); const was = g.session; g.session = session; marks(); // shown at once, so a quick second press builds on the first
      try { await (last = last.catch(() => {}).then(() => AL.invoke('set_game', { id, session }))); } catch (x) { if (g.session === session) g.session = was; fail(x); marks(); }
    }
    function marks() {
      $$('[data-ses]', main).forEach(b => b.setAttribute('aria-pressed', String(state({ id: b.dataset.ses }) === b.dataset.v)));
      $$('[data-coolkey]', main).forEach(b => b.setAttribute('aria-pressed', String(coolKey(g.session) === b.dataset.coolkey)));
    }
    $$('[data-ses]', main).forEach(b => b.addEventListener('click', () => { const s = { ...g.session }; if (b.dataset.v === 'keep') delete s[b.dataset.ses]; else s[b.dataset.ses] = b.dataset.v === 'on'; save(s); }));
    $$('[data-coolkey]', main).forEach(b => b.addEventListener('click', () => { const s = Object.fromEntries(Object.entries(g.session).filter(([k]) => !k.startsWith('cool='))); if (b.dataset.coolkey) s[b.dataset.coolkey] = true; save(s); }));
    $$('[data-preset]', main).forEach(b => b.addEventListener('click', () => save(Object.fromEntries(Object.entries(presets[b.dataset.preset][1]).filter(([k]) => k.startsWith('cool=') || d.session.some(t => t.id === k && t.on != null))))));
    $('#start', main).addEventListener('click', () => play(g.id, fail));
    $$('[data-frame]', main).forEach(b => b.addEventListener('click', async () => { fail(); try { await AL.invoke('set_game', { id, borderless: b.dataset.frame }); $$('[data-frame]', main).forEach(x => x.setAttribute('aria-pressed', String(x === b))); } catch (x) { fail(x); } }));
    const exe = $('#exe', main);
    if (exe) exe.addEventListener('change', async () => { try { await AL.invoke('set_game', { id, exe: exe.value }); AL.route(); } catch (x) { fail(x); } });
    $('#hide', main).addEventListener('click', async () => {
      try { if (g.manual) await AL.invoke('remove_game', { id }); else await AL.invoke('set_game', { id, hidden: !g.hidden }); location.hash = '#games'; } catch (x) { fail(x); }
    });
  }
  AL.pages.games = (main, id) => id ? detail(main, id) : list(main);
})();
