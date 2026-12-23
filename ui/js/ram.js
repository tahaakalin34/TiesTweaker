/* Akıllı RAM: who uses the memory, closing what is not needed, and an honest "empty" button. */
(function () {
  const { $, $$, esc } = AL;
  const nice = n => n.replace(/\.exe$/i, '');

  AL.pages.ram = async main => {
    let [v, p] = await Promise.all([AL.invoke('ram_view'), AL.invoke('get_prefs')]);
    const picked = new Set(); let later;
    main.innerHTML = `<h1>Akıllı RAM</h1><p class="intro">Gerçek kazanç, işine yaramayan programı kapatmaktan gelir. Boşaltmanın sonucunu iki kez ölçüp olduğu gibi yazıyoruz.</p>
      <section class="card stage"><div id="mem"></div>
        <div class="bar"><button class="btn btn--primary" id="empty">RAM'i boşalt</button><button class="btn" id="deep">Dosya önbelleğini de sil</button></div><p class="msg" role="status" id="rm"></p></section>
      <section class="rack"><h2>Kim yiyor</h2><p>Kapatmak için seç. "Oyunda kapat" dediklerin, bir oyun açılınca kendiliğinden kapanır.</p>
        <div class="bar"><button class="btn btn--primary" id="close" disabled>Seçilenleri kapat</button><button class="btn btn--sm" id="again">Yenile</button></div><ul class="rows procs" id="who"></ul></section>
      <section class="rack"><h2>Oyun açıkken</h2><p>Ties Tweaker açık olduğu sürece çalışır.</p><ul class="rows" id="auto"></ul></section>`;
    const say = (t, bad) => { const m = $('#rm', main); m.textContent = t || ''; m.classList.toggle('msg--bad', !!bad); };

    const mem = m => { v.memory = m; const used = 100 * (1 - m.availableMb / m.totalMb);
      $('#mem', main).innerHTML = `<dl class="nums"><div><dt>Dolu</dt><dd>%${AL.num(used)}</dd></div><div><dt>Oyuna hazır</dt><dd>${AL.mb(m.availableMb)}</dd></div><div><dt>Toplam</dt><dd>${AL.mb(m.totalMb)}</dd></div><div><dt>Dosya önbelleği</dt><dd>${AL.mb(m.cacheMb)}</dd></div></dl>${AL.bar(used, used >= 80)}`; };
    function who() {
      const max = Math.max(1, ...v.groups.map(g => g.mb)), list = p.closeList.map(x => x.toLowerCase());
      for (const n of [...picked]) if (!v.groups.some(g => g.name === n)) picked.delete(n);
      $('#who', main).innerHTML = v.groups.slice(0, 40).map(g => { const app = g.kind === 'app', on = list.includes(g.name.toLowerCase());
        return `<li>${app ? `<input type="checkbox" data-n="${esc(g.name)}" aria-label="${esc(nice(g.name))} seç"${picked.has(g.name) ? ' checked' : ''}>` : '<span></span>'}<b title="${esc(g.path)}">${esc(nice(g.name))}${g.count > 1 ? `<small>×${g.count}</small>` : ''}</b><span class="thin" style="--w:${(100 * g.mb / max).toFixed(1)}%"></span><span class="n">${AL.mb(g.mb)}</span>${app ? `<button type="button" class="btn btn--sm pin" data-pin="${esc(g.name)}" aria-pressed="${on}">Oyunda kapat</button>` : `<span class="why">${esc(g.why)}</span>`}</li>`; }).join('');
      const b = $('#close', main), sum = v.groups.filter(g => picked.has(g.name)).reduce((s, g) => s + g.mb, 0);
      b.disabled = !picked.size; b.textContent = picked.size ? `${picked.size} programı kapat (${AL.mb(sum)})` : 'Seçilenleri kapat';
    }
    function auto() {
      const row = (t, d, c) => `<li><div><h3>${t}</h3><p>${d}</p></div>${c}</li>`;
      $('#auto', main).innerHTML = row('Kapatılacaklar', p.closeList.length ? esc(p.closeList.map(nice).join(', ')) : 'Yukarıdaki listeden seç. Kaydedilmemiş işin varsa program kendi sorusunu sorar, zorla kapatılmaz.', p.closeList.length ? '<button class="btn btn--sm" id="clear">Listeyi boşalt</button>' : '')
        + row('Oyun bitince geri aç', 'Kapatılan programlar yeniden başlar.', AL.sw('Oyun bitince geri aç', p.reopen, 'data-p="reopen"'))
        + row('RAM dolunca kendiliğinden boşalt', `Oyun açıkken RAM %${p.emptyAt} dolarsa arka plandakileri boşaltır, 5 dakikada en çok bir kez. Oyuna dokunmaz.`, AL.sw('RAM dolunca kendiliğinden boşalt', p.autoEmpty, 'data-p="autoEmpty"'))
        + (p.autoEmpty ? row('Sınır', '', `<div class="range-row"><input type="range" id="at" min="60" max="98" step="1" value="${p.emptyAt}" aria-label="Boşaltma sınırı"><output>%${p.emptyAt}</output></div>`) : '');
      $$('[data-p]', main).forEach(b => b.onclick = () => put({ [b.dataset.p]: !p[b.dataset.p] }));
      const c = $('#clear', main), at = $('#at', main);
      if (c) c.onclick = () => put({ closeList: [] });
      if (at) { at.oninput = () => at.nextElementSibling.textContent = '%' + at.value; at.onchange = () => put({ emptyAt: +at.value }); }
    }
    const put = async patch => { try { p = { ...p, ...await AL.setPrefs(patch) }; } catch (e) { say(e, true); } who(); auto(); };
    const reload = async () => { v = await AL.invoke('ram_view'); if (!main.isConnected) return; mem(v.memory); who(); };

    $('#who', main).addEventListener('click', e => {
      const n = e.target.dataset.n, pin = e.target.dataset.pin;
      if (n) { picked.has(n) ? picked.delete(n) : picked.add(n); who(); const again = $$('[data-n]', main).find(x => x.dataset.n === n); if (again) again.focus(); }
      if (pin) { const has = p.closeList.some(x => x.toLowerCase() === pin.toLowerCase()); put({ closeList: has ? p.closeList.filter(x => x.toLowerCase() !== pin.toLowerCase()) : [...p.closeList, pin] }); }
    });
    $('#close', main).onclick = async e => {
      const names = [...picked], before = v.memory.availableMb;
      e.target.disabled = true; e.target.textContent = 'Kapanmaları bekleniyor…'; say();
      let left = (await AL.invoke('ram_close', { names, force: false })).filter(c => c.left);
      if (left.length && await AL.ask('Bazıları kapanmadı', `${left.map(c => nice(c.name)).join(', ')} hâlâ açık. Simge durumunda çalışıyor ya da sana bir şey soruyor olabilir. Zorla kapatırsan kaydedilmemiş işin gider.`, 'Zorla kapat')) left = (await AL.invoke('ram_close', { names: left.map(c => c.name), force: true })).filter(c => c.left);
      picked.clear(); await reload();
      const got = v.memory.availableMb - before;
      say(left.length ? `${left.map(c => nice(c.name)).join(', ')} açık kaldı.` : got > 50 ? `Kapandı, oyuna ${AL.mb(got)} daha kaldı.` : 'Kapandı. Zaten az yer tutuyorlardı.');
    };
    $('#again', main).onclick = reload;
    async function measured(work, done) {
      $$('.stage .btn', main).forEach(b => b.disabled = true); clearTimeout(later); say('Çalışıyor…');
      try {
        const r = await work(); mem(r.after); say(`${done(r)} Birazdan tekrar ölçüyorum, çünkü Windows kullanılanı geri alır.`);
        later = setTimeout(async () => {
          if (!main.isConnected) return;
          const now = await AL.invoke('ram_status'), kept = now.availableMb - r.before.availableMb; mem(now);
          say(`${done(r)} 20 saniye sonra bunun ${kept > 50 ? `${AL.mb(Math.min(kept, r.freedMb))} kadarı duruyor.` : 'neredeyse hepsi geri doldu. Bu PC\'de boşaltmanın faydası yok, program kapatmak daha iyi.'}`);
        }, 20000);
      } catch (e) { say(e, true); }
      $$('.stage .btn', main).forEach(b => b.disabled = false);
    }
    $('#empty', main).onclick = () => measured(() => AL.invoke('ram_empty'), r => `${r.programs} program boşaltıldı, ${AL.mb(r.freedMb)} açıldı.`);
    $('#deep', main).onclick = async () => {
      if (!await AL.ask('Dosya önbelleğini sil', 'Önbellek zaten boş RAM sayılır, oyun isteyince anında verilir. Silince FPS artmaz, sonraki açılışlar kısa süre yavaşlar. Sadece uzun süre açık kalan PC\'de takılma varsa dene. Windows yönetici izni ister.', 'Yine de sil')) return;
      measured(async () => { const before = v.memory, after = await AL.invoke('ram_cache'); return { before, after, freedMb: Math.max(0, before.cacheMb - after.cacheMb) }; }, r => `Önbellekten ${AL.mb(r.freedMb)} silindi.`);
    };
    mem(v.memory); who(); auto();
  };
})();
