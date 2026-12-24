/* Lag Azaltıcı: where the delay comes from, and the few things on this side of the line that can be fixed. */
(function () {
  const { $, $$, esc } = AL;
  let last = null, load = null, speed = null, towns = null, job = null, view = null; // kept while other pages are open; view = the page as it is now
  const loss = l => T`%${AL.num(100 * l.lost / Math.max(1, l.sent), l.lost ? 1 : 0)}`;
  const line = (name, note, l, max) => `<div><h3>${name}<span>${note}</span></h3>${l ? `<p class="big">${AL.num(l.median, l.median < 10 ? 1 : 0)} ms<small>${T`oynama ${AL.num(l.jitter, 1)} ms, kayıp ${loss(l)}`}</small></p>${AL.ticks(l.graph, max)}` : `<p class="muted">${T`Modem ping isteğine cevap vermiyor. Bu bir sorun değil.`}</p>`}</div>`;
  const rate = (name, l) => `<div><h3>${name}<span>Cloudflare</span></h3><p class="big">${AL.num(l.mbps, l.mbps < 10 ? 1 : 0)} Mbps<small>${T`${AL.num(l.mbps / 8, l.mbps < 80 ? 1 : 0)} MB/sn`}</small></p>${AL.bar(100 * Math.log10(1 + l.mbps) / 3)}</div>`;

  // The button that was pressed shows how far it is, also after coming back to this page.
  const WORDS = { ping: T('Ping ölçülüyor'), down: T('İndirme ölçülüyor'), up: T('Yükleme ölçülüyor') }, PART = { go: { ping: [0, .4], down: [.4, .7], up: [.7, 1] }, full: { ping: [0, .25], down: [.25, .62], up: [.62, 1] } };
  function paint() {
    for (const [id, name] of [['go', T('Bağlantımı ölç')], ['full', T('Hat doluyken ölç')]]) {
      const b = $('#' + id); if (!b) continue; const on = !!job && job.id === id;
      b.disabled = !!job; b.setAttribute('aria-busy', String(on)); b.style.setProperty('--p', on ? 100 * job.at + '%' : '0%');
      const t = on ? WORDS[job.step] : name; if (b.firstElementChild.textContent !== t) b.firstElementChild.textContent = t;
    }
  }
  AL.on('net', ([step, at]) => { if (!job) return; const [a, z] = PART[job.id][step]; job.step = step; job.at = Math.max(job.at, a + (z - a) * at); paint(); });

  AL.pages.lag = async main => {
    let p = await AL.invoke('get_prefs'), steady = await AL.invoke('wifi_steady', { on: null }).catch(() => false);
    main.innerHTML = `<h1>${T`Lag Azaltıcı`}</h1><p class="intro">${T`Pingi sihirle düşüren program yoktur. Burası gecikmenin nereden geldiğini bulur, senin tarafında düzelebilecek ne varsa düzeltir.`}</p>
      <section class="card stage"><div id="net"><p class="muted">${T`Ping, indirme ve yükleme hızını ölçer. Yaklaşık 15 saniye sürer, en çok 100 MB internet harcar. Ölçerken indirme yapma.`}</p></div>
        <div class="bar"><button class="btn btn--primary linebtn" id="go"><span>${T`Bağlantımı ölç`}</span></button><button class="btn linebtn" id="full"><span>${T`Hat doluyken ölç`}</span></button></div><p class="msg" role="status" id="nm"></p></section>
      <section class="rack"><h2>${T`İnterneti kim kullanıyor`}</h2><p>${T`Tahmindir: Windows kesin bilgiyi yalnızca yöneticiye verir. İnternete bağlıyken diske hızlı yazanları gösterir.`}</p><div><div class="bar"><button class="btn btn--sm" id="busy">${T`Bak`}</button></div><div id="who"></div></div></section>
      <section class="rack"><h2>${T`Sunuculara uzaklık`}</h2><p>${T`Oyun sunucularının çoğu bu şehirlerde. Oyundaki pinge yakındır, aynısı değildir.`}</p><div><div class="bar"><button class="btn btn--sm" id="far">${T`Ölç`}</button></div><ul class="towns" id="towns"></ul></div></section>
      <section class="rack"><h2>${T`Düzeltmeler`}</h2><ul class="rows" id="fix"></ul></section>`;
    const say = (t, bad) => { const m = $('#nm', main); if (!m) return; m.textContent = t || ''; m.classList.toggle('msg--bad', !!bad); };

    function show() {
      if (!last || !$('#net', main)) return;
      const all = [last.home, last.outside, load && load.down.ping, load && load.up.ping].filter(Boolean), max = Math.max(20, ...all.map(l => l.worst));
      const a = last.adapter, tips = (load || last).tips;
      $('#net', main).innerHTML = `<div class="lines">${line(T('Modeme kadar'), a ? (a.wifi ? 'Wi-Fi' : T('Kablo')) + (a.mbps ? T`, ${AL.num(a.mbps)} Mbps bağlantı` : '') : '', last.home, max)}${line(T('İnternete kadar'), 'Cloudflare', last.outside, max)}
        ${load ? line(T('İndirme yaparken'), 'Ping', load.down.ping, max) + line(T('Yükleme yaparken'), 'Ping', load.up.ping, max) : ''}${speed ? rate(T('İndirme hızı'), speed[0]) + rate(T('Yükleme hızı'), speed[1]) : ''}</div>
        <ul class="tips">${tips.map(t => `<li class="t-${t.level}"><h3>${esc(t.title)}</h3><p>${esc(t.detail)}${t.how ? ' ' + esc(t.how) : ''}</p></li>`).join('')}</ul>`;
    }
    const run = async (id, work) => { if (job) return; job = { id, step: 'ping', at: 0 }; paint(); view.say(); try { await work(); } catch (e) { view.say(e, true); } job = null; paint(); view.show(); };
    $('#go', main).onclick = () => run('go', async () => {
      last = await AL.invoke('net_idle'); load = speed = null; view.show();
      if (last.outside.lost === last.outside.sent) return; // no internet: nothing to be fast or slow
      speed = await AL.invoke('net_speed'); view.say(T`${AL.num(speed[0].usedMb + speed[1].usedMb)} MB kullanıldı.`);
    });
    $('#full', main).onclick = async () => {
      if (!await AL.ask(T('Hat doluyken ölç'), T('Hattını yaklaşık 15 saniye doldurup pingin ne kadar arttığına bakar. En çok 250 MB internet harcar. Kotalı ya da mobil bağlantıda yapma.'), T('Başlat'))) return;
      run('full', async () => { last = await AL.invoke('net_idle'); load = await AL.invoke('net_load'); speed = [load.down, load.up]; view.say(T`${AL.num(load.down.usedMb + load.up.usedMb)} MB kullanıldı.`); });
    };
    $('#busy', main).onclick = async e => {
      const b = e.target, w = $('#who', main); b.disabled = true; b.textContent = T('Bakılıyor…');
      const r = await AL.invoke('net_busy').catch(() => null);
      w.innerHTML = r ? `<p>${T`Şu an ${AL.num(r.downMbps, 1)} Mbps iniyor, ${AL.num(r.upMbps, 1)} Mbps çıkıyor.`}</p>${r.apps.length ? `<ul class="rows">${r.apps.map(a => `<li><div><h3>${esc(a.name.replace(/\.exe$/i, ''))}</h3><p>${T`Yaklaşık ${AL.num(a.mbps)} Mbps`}</p></div><button class="btn btn--sm" data-end="${esc(a.name)}">${T`Kapat`}</button></li>`).join('')}</ul>` : `<p class="muted">${r.downMbps < 2 ? T('Büyük bir indirme görünmüyor.') : T('İndirme var ama hangi programdan geldiği anlaşılmıyor. Video izleme de olabilir.')}</p>`}` : `<p class="msg msg--bad">${T`Okunamadı`}</p>`;
      $$('[data-end]', w).forEach(x => x.onclick = async () => { x.disabled = true; x.textContent = T('Kapanıyor…'); const [c] = await AL.invoke('ram_close', { names: [x.dataset.end], force: false }); x.textContent = c.left ? T('Kapanmadı, kendisinden durdur') : T('Kapandı'); });
      b.disabled = false; b.textContent = T('Tekrar bak');
    };
    const drawTowns = () => { if (!towns) return; const max = Math.max(...towns.map(t => t.ms || 0), 1); $('#towns', main).innerHTML = towns.map(t => `<li><span>${esc(t.name)}</span><i class="thin" style="--w:${t.ms ? 100 * t.ms / max : 0}%"></i><span>${t.ms ? AL.num(t.ms) + ' ms' : T('Ulaşılamadı')}</span></li>`).join(''); };
    $('#far', main).onclick = async e => { e.target.disabled = true; e.target.textContent = T('Ölçülüyor…'); towns = await AL.invoke('net_regions').catch(() => towns); drawTowns(); e.target.disabled = false; e.target.textContent = T('Tekrar ölç'); };

    function fix() {
      const row = (t, d, c) => `<li><div><h3>${t}</h3><p>${d}</p></div>${c}</li>`;
      $('#fix', main).innerHTML = row(T('Sabit Wi-Fi'), T('Wi-Fi kartın arada bir başka ağları arar ve ping sıçrar. Açıkken aramaz. Ties Tweaker kapanınca kendiliğinden eski hâline döner.'), AL.sw(T('Sabit Wi-Fi'), steady, 'id="steady"'))
        + row(T('Oyunda Sabit Wi-Fi'), T('Oyun açılınca açılır, kapanınca kapanır.'), AL.sw(T('Oyunda Sabit Wi-Fi'), p.steadyWifi, 'id="steadyGame"'))
        + row(T('Güncellemeleri başkalarına yollama'), T('Windows yükleme hattını güncelleme paylaşmak için kullanabilir.'), `<a class="btn btn--sm" href="#bench/delivery_opt">${T`Tezgâhta aç`}</a>`)
        + row(T('DNS değiştirmek'), T('Oyundaki pingi düşürmez. DNS yalnızca adres bulurken kullanılır, oyun sunucusuna bağlanınca devreden çıkar.'), '');
      $('#steady', main).onclick = async () => { try { steady = await AL.invoke('wifi_steady', { on: !steady }); say(); } catch (e) { say(e, true); $('#nm', main).scrollIntoView({ block: 'center' }); } fix(); };
      $('#steadyGame', main).onclick = async () => { p = { ...p, ...await AL.setPrefs({ steadyWifi: !p.steadyWifi }) }; fix(); };
    }
    view = { show, say }; show(); drawTowns(); fix(); paint();
  };
})();
