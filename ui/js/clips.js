/* Klipler: what was saved, a player that can cut, and the switch for the recorder. Everything stays on this PC. */
(function () {
  const { $, $$, esc } = AL;
  const src = id => `http://clip.localhost/${id}`;
  const time = s => `${Math.floor(s / 60)}:${String(Math.floor(s % 60)).padStart(2, '0')}`, exact = s => T`${AL.num(s, 1)} sn`;
  const size = b => { const m = b / (1 << 20); return m >= 1024 ? AL.num(m / 1024, 1) + ' GB' : AL.num(m, m < 10 ? 1 : 0) + ' MB'; };
  const day = at => new Date(at).toLocaleString(LANG.locale, { day: 'numeric', month: 'long', hour: '2-digit', minute: '2-digit' });
  const PLAY = '<svg viewBox="0 0 24 24" aria-hidden="true"><path d="M7 4.500v15L19.500 12z"/></svg>';

  AL.pages.clips = async (main, open) => {
    let v, p, game = '', poll;
    const load = async () => { [v, p] = await Promise.all([AL.invoke('clips_view'), AL.invoke('get_prefs')]); };
    await load();
    main.innerHTML = `<h1>${T`Klipler`}</h1><p class="intro">${T`Oyunda güzel bir şey olunca kısayola bas, son saniyeler kaydolsun. Kayıtlar bilgisayarından çıkmaz.`}</p>
      <section class="card cam"><div><h2 id="camT"></h2><p id="camS" role="status"></p></div><div class="bar"><button type="button" class="btn btn--primary" id="shoot">${T`Şimdi klip al`}</button><button type="button" class="btn" id="dir">${T`Klasörü aç`}</button><a class="btn" href="#settings/clips">${T`Ayarlar`}</a></div></section>
      <details class="cost"><summary>${T`Kaç FPS yiyor?`}</summary><p id="costT">${T`Oyun açıkken kaydı kapatıp açarak ölçerim, sayaç için Windows bir kez izin sorar. Yaklaşık iki dakika sürer, hep aynı sahnede oyna.`}</p><div class="bar"><button type="button" class="btn btn--sm" id="cost">${T`Ölç`}</button></div></details><p class="msg msg--bad" role="status" id="cerr"></p><div id="clist"></div>`;
    const fail = e => { $('#cerr', main).textContent = e ? String(e) : ''; };
    function status() {
      const key = AL.keyName(p.clipKey), f = v.filming;
      $('#camT', main).textContent = !p.clips ? T('Klip kaydı kapalı') : f ? T`${f[0]} izleniyor` : T('Hazır, oyunu bekliyor');
      $('#camS', main).textContent = !p.clips ? T('Açınca, oyun açıkken görüntüyü ekran kartının kendi kodlayıcısı sıkıştırır. Oyuna dokunmaz.') : v.problem ? T`Kayıt başlamadı: ${v.problem}` : f ? T`Son ${Math.round(f[1])} saniye hazır. Kısayol: ${key}` : T`Oyun açılınca kendiliğinden başlar. Kısayol: ${key}`;
      $('#shoot', main).textContent = p.clips ? T('Şimdi klip al') : T('Klip kaydını aç'); $('#shoot', main).disabled = p.clips && !f;
    }
    function draw() {
      status();
      const games = [...new Set(v.clips.map(c => c.name))].sort((a, b) => a.localeCompare(b, LANG.code)), list = v.clips.filter(c => !game || c.name === game);
      $('#clist', main).innerHTML = v.clips.length ? `<div class="bar"><select id="cg" aria-label="${T`Oyuna göre süz`}"><option value="">${T`Bütün oyunlar`}</option>${games.map(g => `<option${g === game ? ' selected' : ''}>${esc(g)}</option>`).join('')}</select><span class="muted">${T`${list.length} klip, ${size(list.reduce((n, c) => n + c.bytes, 0))}`}</span></div>
        <ul class="clips">${list.map(c => `<li${c.gone ? ' class="lost"' : ''}><button type="button" data-clip="${c.id}" aria-label="${T`${esc(c.title)} klibini aç`}"><span class="still">${c.gone ? '' : `<img src="${src(c.id)}.png" alt="" loading="lazy">`}${PLAY}<time>${time(c.seconds)}</time></span><b>${esc(c.title)}</b><span class="muted">${c.gone ? T('Dosyası yerinde yok') : `${day(c.at)} · ${size(c.bytes)}`}</span></button></li>`).join('')}</ul>`
        : `<div class="card empty">${T`Henüz klibin yok. Klip kaydını aç, bir oyuna gir ve kısayola bas.`}</div>`;
      const s = $('#cg', main); if (s) s.addEventListener('change', () => { game = s.value; draw(); });
      $$('[data-clip]', main).forEach(b => b.addEventListener('click', () => player(v.clips.find(c => c.id === +b.dataset.clip))));
      $$('.still img', main).forEach(i => i.addEventListener('error', () => i.remove()));
    }
    const again = async () => { await load(); draw(); };

    function player(c) {
      const d = document.createElement('dialog'); d.className = 'ask clip'; d.setAttribute('aria-labelledby', 'clipT');
      d.innerHTML = `<h2 class="sr" id="clipT">${esc(c.title)}</h2>${c.gone ? `<p class="empty">${T`Bu klibin dosyası taşınmış ya da silinmiş.`}</p>` : `<video src="${src(c.id)}" controls autoplay></video>
        <div class="trim"><div class="trimbar"><i></i><input type="range" min="0" max="${c.seconds}" step="0.1" value="0" aria-label="${T`Kesitin başı`}"><input type="range" min="0" max="${c.seconds}" step="0.1" value="${c.seconds}" aria-label="${T`Kesitin sonu`}"></div><span id="tl"></span><button type="button" class="btn btn--sm" data-c="cut" disabled>${T`Kesiti kaydet`}</button></div>`}
        <label class="field"><span>${T`Klibin adı`}</span><input type="text" maxlength="80" value="${esc(c.title)}"></label><p class="msg" role="status"></p>
        <div class="bar">${c.gone ? '' : `<button type="button" class="btn btn--primary" data-c="copy">${T`Dosyayı kopyala`}</button><button type="button" class="btn" data-c="show">${T`Klasörde göster`}</button>`}<button type="button" class="btn" data-c="del">${c.gone ? T('Listeden kaldır') : T('Sil')}</button><button type="button" class="btn" data-c="close">${T`Kapat`}</button></div>`;
      document.body.append(d);
      const vid = $('video', d), msg = t => { $('.msg', d).textContent = t; }, [a, b] = $$('.trimbar input', d), name = $('input[type=text]', d);
      const trim = e => {
        if (b.value - a.value < 1) { if (e && e.target === b) b.value = +a.value + 1; else a.value = b.value - 1; }
        $('.trimbar i', d).style.cssText = `left:${100 * a.value / c.seconds}%;right:${100 - 100 * b.value / c.seconds}%`;
        const whole = +a.value < .05 && +b.value > c.seconds - .15; $('#tl', d).textContent = whole ? T('Uçları çekerek kes') : exact(b.value - a.value); $('[data-c=cut]', d).disabled = whole;
        if (e) { vid.pause(); vid.currentTime = +e.target.value; }
      };
      if (a) { a.addEventListener('input', trim); b.addEventListener('input', trim); trim(); }
      name.addEventListener('change', async () => { try { await AL.invoke('clip_rename', { id: c.id, title: name.value }); msg(T('Adı değişti.')); } catch (e) { msg(String(e)); } });
      d.addEventListener('click', async e => {
        const x = e.target.closest('[data-c]'); if (!x) return; const k = x.dataset.c;
        if (k === 'close') return d.close();
        x.disabled = true;
        try {
          if (k === 'copy') { await AL.invoke('clip_copy', { id: c.id }); msg(T('Kopyalandı. Discord\'da ya da bir klasörde Ctrl+V yap.')); }
          if (k === 'show') await AL.invoke('clip_show', { id: c.id });
          if (k === 'cut') { await AL.invoke('clip_cut', { id: c.id, from: +a.value, to: +b.value }); msg(T('Kesit yeni bir klip olarak kaydedildi, asıl klip duruyor.')); }
          if (k === 'del') {
            if (!x.dataset.sure) { x.dataset.sure = 1; x.textContent = c.gone ? T('Emin misin? Kaldır') : T('Çöp kutusuna at'); }
            else { if (vid) { vid.removeAttribute('src'); vid.load(); await new Promise(r => setTimeout(r, 250)); } await AL.invoke('clip_delete', { id: c.id }); return d.close(); }
          }
        } catch (err) { msg(String(err)); }
        x.disabled = false;
      });
      d.addEventListener('close', () => { d.remove(); again().catch(fail); });
      d.showModal();
    }
    $('#shoot', main).addEventListener('click', async e => {
      const b = e.currentTarget; fail(); b.disabled = true;
      try { if (!p.clips) { await AL.setPrefs({ clips: true }); await AL.invoke('hotkeys', { reload: true }); await load(); draw(); return; } await AL.invoke('clip_save'); await again(); } catch (x) { fail(x); b.disabled = false; }
    });
    const told = r => { const d = -r.result.avg, l = -r.result.low, n = Math.max(1, r.result.noise); $('#costT', main).textContent = `${r.game}, ${new Date(r.at).toLocaleDateString(LANG.locale)}: ${Math.abs(d) < n && Math.abs(l) < n ? T`fark ölçülemedi. Ortalama ${AL.num(r.result.before.avg)} FPS, kayıt açıkken ${AL.num(r.result.after.avg)}. %${AL.num(n, 1)} altını şans saydım.` : `${T`ortalama ${AL.num(r.result.before.avg)} FPS, kayıt açıkken ${AL.num(r.result.after.avg)} (%${AL.num(Math.abs(d), 1)} ${d > 0 ? T('düşük') : T('yüksek')}). En kötü %1: ${AL.num(r.result.before.low)} ve ${AL.num(r.result.after.low)}.`}${d > n || l > n ? ` ${T`Ağır gelirse Ayarlar'dan 720p ya da 30 FPS seç.`}` : ''}`}`; $('#cost', main).textContent = T('Yeniden ölç'); };
    if (AL.store.get('clipCost')) told(AL.store.get('clipCost'));
    $('#cost', main).addEventListener('click', async e => {
      const b = e.currentTarget; b.disabled = true; fail(); $('#costT', main).textContent = T('Ölçülüyor. İzin penceresini onayla, oyuna dön ve aynı yerde oynamaya devam et.');
      try { const r = { ...await AL.invoke('clip_cost', { delay: AL.measure().delay }), at: Date.now() }; AL.store.set('clipCost', r); told(r); AL.click('open'); } catch (x) { $('#costT', main).textContent = T('Ölçülemedi.'); fail(x); }
      b.disabled = false;
    });
    $('#dir', main).addEventListener('click', () => AL.invoke('clip_folder').catch(fail));
    draw();
    if (open) { const c = v.clips.find(c => c.id === +open); if (c) setTimeout(() => player(c)); }
    poll = setInterval(async () => { if (!main.isConnected) { if (poll.seen) clearInterval(poll.id); return; } poll.seen = true; try { const n = await AL.invoke('clips_view'), more = n.clips.length !== v.clips.length; v = n; more ? draw() : status(); } catch (e) {} }, 2000);
    poll = { id: poll, seen: false };
  };
  AL.on('clip', c => AL.toast(T`Klip kaydedildi: ${c.name}, ${Math.round(c.seconds)} saniye`));
})();
