/* Check-up: reads the PC and explains what it found. Changes nothing. */
(function () {
  const { esc } = AL;
  const gb = n => n == null ? '?' : Number(n).toLocaleString(LANG.locale, { maximumFractionDigits: 1 });
  const LEVELS = { fix: [T('Düzelt'), T('Şimdi düzeltmeye değer')], look: [T('Bak'), T('Karar senin')], ok: [T('Sağlam'), T('Dokunma, iyi')] };

  function gauge(pct, label, value, side, good) {
    const a = -120 + 240 * AL.clamp(pct, 0, 100) / 100;
    const ticks = Array.from({ length: 11 }, (_, i) => `<line x1="60" y1="14" x2="60" y2="${i % 5 ? 19 : 23}" transform="rotate(${-120 + 24 * i} 60 60)"/>`).join('');
    return `<figure class="gauge${good ? ' gauge--good' : ''}" role="img" aria-label="${esc(label)}: ${esc(value)}">
      <svg viewBox="0 0 120 104" aria-hidden="true"><path class="arc" d="M18.4 84 A48 48 0 1 1 101.6 84"/><path class="arc red" d="M107.7 55 A48 48 0 0 1 101.6 84"/>
      <g class="ticks">${ticks}</g><g class="needle" style="--a:${a}deg"><path d="M57.5 62 L60 22 L62.5 62 Z"/></g><circle class="hub" cx="60" cy="60" r="6"/></svg>
      ${AL.meter(pct, !good && pct >= 80)}<figcaption><b>${esc(value)}</b><span class="label">${esc(label)}</span><span class="side">${esc(side)}</span></figcaption></figure>`;
  }

  /* Put away with the x. It comes back by itself when it gets worse (a new title, or a disk that lost a quarter of its free space). */
  const away = () => AL.store.get('away', {}), rank = { fix: 2, look: 1, ok: 0 };
  const left = (f, s) => { const d = f.id.startsWith('disk') && s.drives.find(d => 'disk' + d.name === f.id); return d ? d.freeGb : null; };
  const isAway = (f, s) => { const a = away()[f.id]; if (!a || f.level === 'ok') return false; const n = left(f, s); return rank[f.level] <= rank[a.level] && (n == null || a.left == null || n > a.left * .75); };
  const X = '<svg viewBox="0 0 10 10" aria-hidden="true"><path d="M1 1l8 8M9 1l-8 8"/></svg>';

  const PAGE = { startup: ['startup', T('Tek tek kapat')], ramload: ['ram', T('Akıllı RAM\'i aç')], driver: ['hardware', T('Donanım sayfasını aç')] };
  function row(f, back) {
    return `<li class="job job--${f.level}" data-find="${esc(f.id)}">${f.level === 'ok' ? '' : back ? `<button type="button" class="btn btn--sm putback" data-back>${T`Geri getir`}</button>` : `<button type="button" class="putaway" data-away aria-label="${T`${esc(f.title)} uyarısını gizle`}" title="${T`Gizle`}">${X}</button>`}<span class="tag">${LEVELS[f.level][0]}</span>
      <div><h3>${esc(f.title)}</h3><p>${esc(f.detail)}</p>${f.how ? `<p class="how"><span class="label">${T`Nereden`}</span>${esc(f.how)}</p>` : ''}${f.tweak ? `<a class="btn btn--sm" href="#bench/${f.tweak}">${T`Tezgâhta aç`}</a>` : PAGE[f.id] ? `<a class="btn btn--sm" href="#${PAGE[f.id][0]}">${PAGE[f.id][1]}</a>` : ''}</div></li>`;
  }

  function render(main, r) {
    const s = r.snapshot, hid = r.findings.filter(f => isAway(f, s)), by = l => r.findings.filter(f => f.level === l && !hid.includes(f)), fix = by('fix').length, look = by('look').length;
    const gpu = s.gpus.find(g => !g.integrated) || s.gpus[0], scr = s.displays.find(d => d.primary) || s.displays[0], sys = s.drives.find(d => d.system);
    const verdict = fix ? [T('Tamir lazım'), 'bad'] : look ? [T('Göz at'), 'warn'] : [T('Sapasağlam'), 'ok'];
    const maxMb = Math.max(1, ...s.topMemory.map(p => p.mb));
    main.innerHTML = `
      <section class="hero">
        <div class="card order">
          <span class="label">${T`Servis raporu · ${new Date(r.takenAt).toLocaleString(LANG.locale, { dateStyle: 'long', timeStyle: 'short' })}`}</span>
          <h1>${fix ? T`${fix} şey düzelmeli` : look ? T('Ciddi sorun yok') : T('Makinen sağlam')}</h1>
          <p>${look ? `${T`${look} konuda karar senin.`} ` : ''}${T`Bu tarama sadece okur, hiçbir ayarını değiştirmedi.`}</p>
          <p class="orderset"><button type="button" class="btn btn--sm" data-setup>${T`Otomatik kurulum`}</button></p>
          <div class="stamp stamp--${verdict[1]}">${verdict[0]}</div>
          <div class="gauges">
            ${gauge(s.memory.loadPercent, 'RAM', T`%${s.memory.loadPercent}`, gb(s.memory.freeGb) + ` ${T`GB boş`}`)}
            ${sys ? gauge(100 * (1 - sys.freeGb / sys.totalGb), T`${sys.name} doluluk`, T`%${Math.floor(100 * (1 - sys.freeGb / sys.totalGb))}`, gb(sys.freeGb) + ` ${T`GB boş`}`) : ''}
            ${scr && scr.maxHz ? gauge(100 * scr.hz / scr.maxHz, T('Ekran hızı'), scr.hz + ' Hz', `${T`En çok`} ` + scr.maxHz + ' Hz', true) : ''}
          </div>
          <button class="btn btn--primary" id="rescan">${T`Yeniden tara`}</button>
        </div>
        <div class="device"><div class="device-top"><span><i class="led on"></i>${T`Makine`}</span><span>${esc(s.os)}</span></div>
          <div class="screen"><dl class="specs">
            <div><dt>${T`Ekran kartı`}</dt><dd>${esc(gpu ? gpu.name : T('Okunamadı'))}</dd><small>${gpu && gpu.vramGb ? gb(gpu.vramGb) + ' GB VRAM' : ''}</small></div>
            <div><dt>${T`İşlemci`}</dt><dd>${esc(s.cpu || T('Okunamadı'))}</dd><small>${T`${s.threads} iş parçacığı`}</small></div>
            <div><dt>RAM</dt><dd>${s.ramModules.length ? s.ramModules.map(m => gb(m.sizeGb)).join(' + ') : gb(s.memory.totalGb)} GB</dd><small>${esc((s.ramModules[0] || {}).kind || '')} ${(s.ramModules[0] || {}).runningMts ? s.ramModules[0].runningMts + ' MT/s' : ''}</small></div>
            <div><dt>${T`Ekran`}</dt><dd>${scr ? `${scr.width} × ${scr.height} <span class="hot">${scr.hz} Hz</span>` : T('Okunamadı')}</dd><small></small></div>
          </dl></div></div>
      </section>
      <section class="bench">
        <div>${['fix', 'look', 'ok'].filter(l => by(l).length).map(l => l === 'ok'
          ? `<details class="shelf"><summary><h2>${LEVELS[l][0]} <span>${by(l).length}</span></h2></summary><ul class="jobs">${by(l).map(f => row(f)).join('')}</ul></details>`
          : `<div class="shelf"><h2>${LEVELS[l][0]} <span>${by(l).length}</span></h2><ul class="jobs">${by(l).map(f => row(f)).join('')}</ul></div>`).join('')}${hid.length ? `<details class="shelf" id="away"><summary><h2>${T`Gizlediklerin`} <span>${hid.length}</span></h2></summary><ul class="jobs">${hid.map(f => row(f, true)).join('')}</ul></details>` : ''}</div>
        <div class="device ram"><div class="device-top"><span>${T`RAM'i kim yiyor`}</span><span>${T`${gb(s.memory.freeGb)} GB boş`}</span></div>
          <div class="screen"><ol class="eaters">${s.topMemory.map(p => `<li><span>${esc(p.name)}${p.count > 1 ? ` <i>×${p.count}</i>` : ''}</span><b>${p.mb >= 1024 ? gb(p.mb / 1024) + ' GB' : Math.round(p.mb) + ' MB'}</b><em style="--w:${100 * p.mb / maxMb}%"></em></li>`).join('')}</ol></div></div>
      </section>`;
    const again = async open => { const box = main.querySelector('.drop') && main.querySelector('.drop').parentElement; render(main, r); if (box) main.prepend(box); if (open && main.querySelector('#away')) main.querySelector('#away').open = true; };
    main.querySelectorAll('[data-away]').forEach(b => b.addEventListener('click', async () => {
      const li = b.closest('.job'), f = r.findings.find(f => f.id === li.dataset.find);
      AL.store.set('away', { ...away(), [f.id]: { level: f.level, left: left(f, s) } });
      if (!AL.reduce) await li.animate([{ height: li.offsetHeight + 'px', opacity: 1 }, { opacity: 0, offset: .5 }, { height: 0, paddingTop: 0, paddingBottom: 0, opacity: 0 }], { duration: 260, easing: 'cubic-bezier(.3,.7,.2,1)' }).finished;
      again(); AL.toast(T('Gizlendi. Kötüleşirse kendiliğinden geri gelir.')); const n = main.querySelector('[data-away]'); if (n) n.focus({ preventScroll: true });
    }));
    main.querySelectorAll('[data-back]').forEach(b => b.addEventListener('click', () => { const a = away(); delete a[b.closest('.job').dataset.find]; AL.store.set('away', a); again(true); }));
    main.querySelector('#rescan').addEventListener('click', async e => {
      e.target.disabled = true; e.target.textContent = T('Taranıyor…');
      render(main, await AL.invoke('scan')); await news(main);
    });
  }

  /** An open Düşüş Alarmı is worth more than anything the scan finds, so it goes first. */
  async function news(main) {
    const d = await AL.invoke('sessions_list').catch(() => null); if (!d || !d.alarms.length) return;
    const box = document.createElement('div'); box.innerHTML = d.alarms.slice(0, 2).map(a => AL.alarmHTML(a, d.names[a.game] || (d.list.find(s => s.game === a.game) || {}).name || T('Oyun'))).join('');
    main.prepend(box); AL.wireAlarms(box, AL.route);
  }
  AL.pages.checkup = async main => { render(main, await AL.invoke('scan')); await news(main); };
})();
