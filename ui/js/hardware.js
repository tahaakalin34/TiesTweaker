/* Donanım: what fits this exact processor and card, and the maker's newest driver. */
(function () {
  const { $, $$, esc } = AL;
  const day = iso => iso ? new Date(iso).toLocaleDateString(LANG.locale, { day: 'numeric', month: 'long', year: 'numeric' }) : '';
  const mb = b => (b / 1048576).toLocaleString(LANG.locale, { maximumFractionDigits: 0 });
  let latest = null, progress = null; // survive page changes, a driver takes minutes to download

  AL.pages.hardware = async main => {
    const [h, tweaks] = await Promise.all([AL.invoke('hardware'), AL.invoke('list_tweaks')]);
    const on = id => (tweaks.find(t => t.id === id) || {}).on, gpu = h.gpus[0];
    const vendor = gpu && ['nvidia', 'amd'].includes(gpu.card.vendor) ? gpu.card.vendor : null;
    main.innerHTML = `<h1>${T`Donanım`}</h1><p class="intro">${T`Öneriler genel değil, senin işlemcine ve ekran kartına göre.`}</p><p class="msg msg--bad" role="status" id="hm"></p>
      <div class="parts">${h.gpus.map((g, i) => `<div class="card"><span class="label">${g.integrated ? T('Dahili grafik') : T('Ekran kartı')}</span><h2>${esc(g.name)}</h2><p>${esc(g.card.label)}${g.vramGb && !g.integrated ? T`, ${Math.round(g.vramGb)} GB bellek` : ''}</p>
          <p>${T`Sürücü ${esc(g.driver || T('okunamadı'))}${g.date ? `<br><span class="muted">${day(g.date)}</span>` : ''}`}</p>
          ${i === 0 && vendor ? '<div id="drv"></div>' : ['nvidia', 'amd', 'intel'].includes(g.card.vendor) ? `<button class="btn btn--sm" data-page="${g.card.vendor}">${T`Üreticinin sayfası`}</button>` : ''}</div>`).join('')}
        <div class="card"><span class="label">${T`İşlemci`}</span><h2>${esc(h.cpuName)}</h2><p>${esc(h.cpu.label)}${h.cpu.hybrid ? T(', hızlı ve yavaş çekirdekli') : ''}${h.cpu.x3d ? T(', ek oyun önbellekli') : ''}</p><p>${h.laptop ? T('Laptop') : T('Masaüstü')}</p></div></div>
      <section class="rack"><h2>${T`Senin modeline göre ayarlar`}</h2><p id="sum"></p><ul class="rows" id="tips"></ul></section>
      <section class="rack"><h2>${T`Bir de bunlara bak`}</h2><p>${T`Bunlar Windows ayarı değil, elle bakman gerekiyor.`}</p><ul class="rows">${h.tips.filter(t => !t.tweak).map(t => `<li><div><h3>${esc(t.title)}</h3><p>${esc(t.why)}</p></div></li>`).join('')}</ul></section>`;
    const fail = x => { $('#hm', main).textContent = x ? String(x) : ''; };

    const tips = h.tips.filter(t => t.tweak && on(t.tweak) != null);
    function drawTips() {
      const off = tips.filter(t => on(t.tweak) !== t.want);
      $('#sum', main).innerHTML = off.length ? `${T`${tips.length} öneriden ${off.length} tanesi sende farklı.`} <button class="btn btn--sm btn--primary" id="all">${T`Önerilenleri uygula`}</button>` : T('Hepsi önerildiği gibi.');
      $('#tips', main).innerHTML = tips.map(t => `<li><div><h3>${esc(t.title)}</h3><p>${esc(t.why)}</p></div>${on(t.tweak) === t.want ? `<span class="badge badge--on">${T`Uygun`}</span>` : `<button class="btn btn--sm" data-fix="${t.tweak}">${T`Uygula`}</button>`}</li>`).join('');
      const fix = async list => {
        $$('.rack button', main).forEach(b => b.disabled = true); fail();
        const errors = [];
        for (const t of list) { try { await AL.invoke('set_tweak', { id: t.tweak, on: t.want }); } catch (e) { errors.push(`${t.title}: ${e}`); } }
        tweaks.splice(0, tweaks.length, ...await AL.invoke('list_tweaks'));
        drawTips(); fail(errors.join('. '));
        if (list.some(t => (tweaks.find(x => x.id === t.tweak) || {}).restart) && !errors.length) AL.toast(T('Bazı ayarlar bilgisayarı yeniden başlatınca geçerli olur.'));
      };
      const all = $('#all', main); if (all) all.onclick = () => fix(off);
      $$('[data-fix]', main).forEach(b => b.onclick = () => fix(tips.filter(t => t.tweak === b.dataset.fix)));
    }
    drawTips();
    $$('[data-page]', main).forEach(b => b.onclick = () => AL.invoke('driver_page', { vendor: b.dataset.page }).catch(fail));

    let ready = !!h.downloaded;
    function drawDriver(state) {
      const box = $('#drv', main); if (!box) return;
      if (progress) box.innerHTML = `<p>${T`İndiriliyor: ${mb(progress.done)} / ${progress.total ? mb(progress.total) : '?'} MB`}</p><progress max="${progress.total || 1}" value="${progress.done}" aria-label="${T`Sürücü indirme`}"></progress><button class="btn btn--sm" id="stop">${T`Durdur`}</button>`;
      else if (state === 'busy') box.innerHTML = `<p class="muted">${T`Üreticinin sitesine bakılıyor…`}</p>`;
      else if (!latest) box.innerHTML = `<div class="bar"><button class="btn btn--sm btn--primary" id="find">${T`Yeni sürücü ara`}</button></div>`;
      else if (ready) box.innerHTML = `<p>${T`${esc(latest.version)} indi, imzası doğrulandı.`}</p><div class="bar"><button class="btn btn--sm btn--primary" id="run">${T`Kurulumu aç`}</button><button class="btn btn--sm" id="del">${T`Dosyayı sil`}</button></div><p class="muted">${T`Kurulum sırasında ekran birkaç kez kararabilir. Oyunları kapat.`}</p>`;
      else if (latest.newer === false) box.innerHTML = `<p><span class="badge badge--on">${T`Sürücün güncel`}</span></p><div class="bar"><button class="btn btn--sm" id="find">${T`Tekrar bak`}</button></div>`;
      else box.innerHTML = `<p><b>${esc(latest.version)}</b> ${latest.newer ? T('çıkmış') : T('son sürüm')}${latest.date ? `<br><span class="muted">${day(latest.date)}</span>` : ''}${latest.security ? `${T`<br>Güvenlik güncellemesi`}` : ''}</p>${latest.newer == null ? `<p class="muted">${T`AMD'nin yükleyicisi kartını tanır ve doğru sürücüyü kendisi seçer.`}</p>` : ''}<div class="bar"><button class="btn btn--sm btn--primary" id="load">${T`İndir`}</button><button class="btn btn--sm" data-page2="${vendor}">${T`Sürüm notları`}</button></div>${h.laptop ? `<p class="muted">${T`Laptopta sorun çıkarsa laptop üreticisinin sürücüsüne dön.`}</p>` : ''}`;
      const on = (s, fn) => { const b = $(s, box); if (b) b.onclick = fn; };
      on('#find', find); on('#load', load); on('#stop', () => AL.invoke('driver_cancel'));
      on('#run', async () => { fail(); try { await AL.invoke('driver_install'); } catch (e) { fail(e); } });
      on('#del', async () => { fail(); try { await AL.invoke('driver_delete'); ready = false; drawDriver(); } catch (e) { fail(e); } });
      on('[data-page2]', () => AL.invoke('driver_page', { vendor }).catch(fail));
    }
    async function find() { fail(); drawDriver('busy'); try { latest = await AL.invoke('driver_check'); } catch (e) { fail(e); } drawDriver(); }
    async function load() {
      fail(); progress = { done: 0, total: 0 }; drawDriver();
      try { await AL.invoke('driver_download'); ready = true; AL.toast(T('Sürücü indi, kurulumu Donanım sayfasından açabilirsin.')); } catch (e) { fail(e); }
      progress = null; drawDriver();
    }
    main.addEventListener('driver', () => drawDriver());
    drawDriver();
    if (vendor && !latest && AL.general().driverCheck) find();
  };

  /** Once a day at start, if the user left it on. Says something only when there is news. */
  AL.driverNews = async () => {
    if (!AL.general().driverCheck || Date.now() - AL.store.get('driver-checked', 0) < 864e5) return;
    try { latest = await AL.invoke('driver_check'); AL.store.set('driver-checked', Date.now()); if (latest.newer) AL.toast(T`Yeni ekran kartı sürücüsü çıkmış: ${latest.version}. Donanım sayfasından indirebilirsin.`); } catch (e) {}
  };
  window.__TAURI__.event.listen('driver', ({ payload }) => { if (!progress) return; progress = payload; const m = $('#main').firstElementChild; if (m) m.dispatchEvent(new Event('driver')); });
})();
