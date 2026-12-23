/* Lag Azaltıcı: where the delay comes from, and the few things on this side of the line that can be fixed. */
(function () {
  const { $, $$, esc } = AL;
  let last = null, load = null, speed = null, towns = null, job = null, view = null; // kept while other pages are open; view = the page as it is now
  const loss = l => `%${AL.num(100 * l.lost / Math.max(1, l.sent), l.lost ? 1 : 0)}`;
  const line = (name, note, l, max) => `<div><h3>${name}<span>${note}</span></h3>${l ? `<p class="big">${AL.num(l.median, l.median < 10 ? 1 : 0)} ms<small>oynama ${AL.num(l.jitter, 1)} ms, kayıp ${loss(l)}</small></p>${AL.ticks(l.graph, max)}` : '<p class="muted">Modem ping isteğine cevap vermiyor. Bu bir sorun değil.</p>'}</div>`;
  const rate = (name, l) => `<div><h3>${name}<span>Cloudflare</span></h3><p class="big">${AL.num(l.mbps, l.mbps < 10 ? 1 : 0)} Mbps<small>${AL.num(l.mbps / 8, l.mbps < 80 ? 1 : 0)} MB/sn</small></p>${AL.bar(100 * Math.log10(1 + l.mbps) / 3)}</div>`;

  // The button that was pressed shows how far it is, also after coming back to this page.
  const WORDS = { ping: 'Ping ölçülüyor', down: 'İndirme ölçülüyor', up: 'Yükleme ölçülüyor' }, PART = { go: { ping: [0, .4], down: [.4, .7], up: [.7, 1] }, full: { ping: [0, .25], down: [.25, .62], up: [.62, 1] } };
  function paint() {
    for (const [id, name] of [['go', 'Bağlantımı ölç'], ['full', 'Hat doluyken ölç']]) {
      const b = $('#' + id); if (!b) continue; const on = !!job && job.id === id;
      b.disabled = !!job; b.setAttribute('aria-busy', String(on)); b.style.setProperty('--p', on ? 100 * job.at + '%' : '0%');
      const t = on ? WORDS[job.step] : name; if (b.firstElementChild.textContent !== t) b.firstElementChild.textContent = t;
    }
  }
  AL.on('net', ([step, at]) => { if (!job) return; const [a, z] = PART[job.id][step]; job.step = step; job.at = Math.max(job.at, a + (z - a) * at); paint(); });

  AL.pages.lag = async main => {
    let p = await AL.invoke('get_prefs'), steady = await AL.invoke('wifi_steady', { on: null }).catch(() => false);
    main.innerHTML = `<h1>Lag Azaltıcı</h1><p class="intro">Pingi sihirle düşüren program yoktur. Burası gecikmenin nereden geldiğini bulur, senin tarafında düzelebilecek ne varsa düzeltir.</p>
      <section class="card stage"><div id="net"><p class="muted">Ping, indirme ve yükleme hızını ölçer. Yaklaşık 15 saniye sürer, en çok 100 MB internet harcar. Ölçerken indirme yapma.</p></div>
        <div class="bar"><button class="btn btn--primary linebtn" id="go"><span>Bağlantımı ölç</span></button><button class="btn linebtn" id="full"><span>Hat doluyken ölç</span></button></div><p class="msg" role="status" id="nm"></p></section>
      <section class="rack"><h2>İnterneti kim kullanıyor</h2><p>Tahmindir: Windows kesin bilgiyi yalnızca yöneticiye verir. İnternete bağlıyken diske hızlı yazanları gösterir.</p><div><div class="bar"><button class="btn btn--sm" id="busy">Bak</button></div><div id="who"></div></div></section>
      <section class="rack"><h2>Sunuculara uzaklık</h2><p>Oyun sunucularının çoğu bu şehirlerde. Oyundaki pinge yakındır, aynısı değildir.</p><div><div class="bar"><button class="btn btn--sm" id="far">Ölç</button></div><ul class="towns" id="towns"></ul></div></section>
      <section class="rack"><h2>Düzeltmeler</h2><ul class="rows" id="fix"></ul></section>`;
    const say = (t, bad) => { const m = $('#nm', main); if (!m) return; m.textContent = t || ''; m.classList.toggle('msg--bad', !!bad); };

    function show() {
      if (!last || !$('#net', main)) return;
      const all = [last.home, last.outside, load && load.down.ping, load && load.up.ping].filter(Boolean), max = Math.max(20, ...all.map(l => l.worst));
      const a = last.adapter, tips = (load || last).tips;
      $('#net', main).innerHTML = `<div class="lines">${line('Modeme kadar', a ? (a.wifi ? 'Wi-Fi' : 'Kablo') + (a.mbps ? `, ${AL.num(a.mbps)} Mbps bağlantı` : '') : '', last.home, max)}${line('İnternete kadar', 'Cloudflare', last.outside, max)}
        ${load ? line('İndirme yaparken', 'Ping', load.down.ping, max) + line('Yükleme yaparken', 'Ping', load.up.ping, max) : ''}${speed ? rate('İndirme hızı', speed[0]) + rate('Yükleme hızı', speed[1]) : ''}</div>
        <ul class="tips">${tips.map(t => `<li class="t-${t.level}"><h3>${esc(t.title)}</h3><p>${esc(t.detail)}${t.how ? ' ' + esc(t.how) : ''}</p></li>`).join('')}</ul>`;
    }
    const run = async (id, work) => { if (job) return; job = { id, step: 'ping', at: 0 }; paint(); view.say(); try { await work(); } catch (e) { view.say(e, true); } job = null; paint(); view.show(); };
    $('#go', main).onclick = () => run('go', async () => {
      last = await AL.invoke('net_idle'); load = speed = null; view.show();
      if (last.outside.lost === last.outside.sent) return; // no internet: nothing to be fast or slow
      speed = await AL.invoke('net_speed'); view.say(`${AL.num(speed[0].usedMb + speed[1].usedMb)} MB kullanıldı.`);
    });
    $('#full', main).onclick = async () => {
      if (!await AL.ask('Hat doluyken ölç', 'Hattını yaklaşık 15 saniye doldurup pingin ne kadar arttığına bakar. En çok 250 MB internet harcar. Kotalı ya da mobil bağlantıda yapma.', 'Başlat')) return;
      run('full', async () => { last = await AL.invoke('net_idle'); load = await AL.invoke('net_load'); speed = [load.down, load.up]; view.say(`${AL.num(load.down.usedMb + load.up.usedMb)} MB kullanıldı.`); });
    };
    $('#busy', main).onclick = async e => {
      const b = e.target, w = $('#who', main); b.disabled = true; b.textContent = 'Bakılıyor…';
      const r = await AL.invoke('net_busy').catch(() => null);
      w.innerHTML = r ? `<p>Şu an ${AL.num(r.downMbps, 1)} Mbps iniyor, ${AL.num(r.upMbps, 1)} Mbps çıkıyor.</p>${r.apps.length ? `<ul class="rows">${r.apps.map(a => `<li><div><h3>${esc(a.name.replace(/\.exe$/i, ''))}</h3><p>Yaklaşık ${AL.num(a.mbps)} Mbps</p></div><button class="btn btn--sm" data-end="${esc(a.name)}">Kapat</button></li>`).join('')}</ul>` : `<p class="muted">${r.downMbps < 2 ? 'Büyük bir indirme görünmüyor.' : 'İndirme var ama hangi programdan geldiği anlaşılmıyor. Video izleme de olabilir.'}</p>`}` : '<p class="msg msg--bad">Okunamadı</p>';
      $$('[data-end]', w).forEach(x => x.onclick = async () => { x.disabled = true; x.textContent = 'Kapanıyor…'; const [c] = await AL.invoke('ram_close', { names: [x.dataset.end], force: false }); x.textContent = c.left ? 'Kapanmadı, kendisinden durdur' : 'Kapandı'; });
      b.disabled = false; b.textContent = 'Tekrar bak';
    };
    const drawTowns = () => { if (!towns) return; const max = Math.max(...towns.map(t => t.ms || 0), 1); $('#towns', main).innerHTML = towns.map(t => `<li><span>${esc(t.name)}</span><i class="thin" style="--w:${t.ms ? 100 * t.ms / max : 0}%"></i><span>${t.ms ? AL.num(t.ms) + ' ms' : 'Ulaşılamadı'}</span></li>`).join(''); };
    $('#far', main).onclick = async e => { e.target.disabled = true; e.target.textContent = 'Ölçülüyor…'; towns = await AL.invoke('net_regions').catch(() => towns); drawTowns(); e.target.disabled = false; e.target.textContent = 'Tekrar ölç'; };

    function fix() {
      const row = (t, d, c) => `<li><div><h3>${t}</h3><p>${d}</p></div>${c}</li>`;
      $('#fix', main).innerHTML = row('Sabit Wi-Fi', 'Wi-Fi kartın arada bir başka ağları arar ve ping sıçrar. Açıkken aramaz. Ties Tweaker kapanınca kendiliğinden eski hâline döner.', AL.sw('Sabit Wi-Fi', steady, 'id="steady"'))
        + row('Oyunda Sabit Wi-Fi', 'Oyun açılınca açılır, kapanınca kapanır.', AL.sw('Oyunda Sabit Wi-Fi', p.steadyWifi, 'id="steadyGame"'))
        + row('Güncellemeleri başkalarına yollama', 'Windows yükleme hattını güncelleme paylaşmak için kullanabilir.', '<a class="btn btn--sm" href="#bench/delivery_opt">Tezgâhta aç</a>')
        + row('DNS değiştirmek', 'Oyundaki pingi düşürmez. DNS yalnızca adres bulurken kullanılır, oyun sunucusuna bağlanınca devreden çıkar.', '');
      $('#steady', main).onclick = async () => { try { steady = await AL.invoke('wifi_steady', { on: !steady }); say(); } catch (e) { say(e, true); $('#nm', main).scrollIntoView({ block: 'center' }); } fix(); };
      $('#steadyGame', main).onclick = async () => { p = { ...p, ...await AL.setPrefs({ steadyWifi: !p.steadyWifi }) }; fix(); };
    }
    view = { show, say }; show(); drawTowns(); fix(); paint();
  };
})();
