/* Tweak Tezgâhı: one physical switch per setting. The switch always shows what Windows says, not what we remember. */
(function () {
  const { $$, esc } = AL;
  const SHELVES = [
    ['green', 'Güvenli raf', 'Çekinmeden dene. Hepsi tek tıkla geri alınır.'],
    ['yellow', 'Deneme rafı', 'Etkisi oyundan oyuna değişir. Dene, hissetmezsen geri al.'],
    ['red', 'Riskli raf', 'Güvenlikten ya da kararlılıktan ödün verir. Bedelini okumadan açma.']
  ];
  const restartNeeded = new Set();
  let sealOpen = false;

  function card(t) {
    const tags = [t.kind, t.admin && 'Yönetici izni', t.restart && 'Yeniden başlatma'].filter(Boolean);
    return `<li class="tweak" data-id="${t.id}">
      <button class="lever" role="switch" aria-checked="${t.on === true}" aria-label="${esc(t.title)}"${t.on == null ? ' disabled' : ''}><span class="lever-slot"><span class="lever-arm"></span></span><span class="lever-text"></span></button>
      <div><h3>${esc(t.title)}</h3><p>${esc(t.what)}</p><p class="cost"><b>Bedeli:</b> ${esc(t.cost)}</p>
      ${t.anticheat ? '<p class="alarm">Valorant ve FACEIT gibi bazı anti-cheat\'ler bu korumayı ister. Kapatırsan oyun açılmayabilir.</p>' : ''}
      <p class="tags">${tags.map(x => `<span class="badge">${esc(x)}</span>`).join(' ')}</p><p class="tested" hidden></p>
      <p class="msg" role="status">${esc(t.problem || (restartNeeded.has(t.id) ? 'Yeniden başlatınca geçerli olur.' : ''))}</p></div></li>`;
  }

  const ghz = v => AL.num(v / 1000, 1) + ' GHz';
  const cool = d => `<section class="rack" id="cool"><h2>${esc(d.title)}</h2><p>${esc(d.what)}</p><div class="card stage"><dl class="nums"><div><dt>İşlemci şu an</dt><dd id="mhz">…</dd></div><div><dt>Sınır</dt><dd id="cap"></dd></div></dl><div id="mhzbar"></div>
      <div class="pick" role="group" aria-label="İşlemcinin en yüksek hızı">${[[null, 'Sınır yok'], ...d.choices].map(([v, n]) => `<button type="button" data-cool="${v ?? ''}">${n}${v ? ` ${ghz(v)}` : ''}</button>`).join('')}</div><p class="msg" role="status"></p><p class="note"><b>Bedeli:</b> ${esc(d.cost)} Sadece bir oyunda istersen oyunun kendi sayfasından seç.</p></div></section>`;
  function wireCool(main, d) {
    const box = main.querySelector('#cool'), $ = s => box.querySelector(s);
    const draw = () => { $('#cap').textContent = d.value ? ghz(d.value) : 'Yok'; $$('[data-cool]', box).forEach(b => b.setAttribute('aria-pressed', String((+b.dataset.cool || null) === d.value))); };
    $$('[data-cool]', box).forEach(b => b.addEventListener('click', async () => {
      const m = $('.msg'); m.textContent = ''; m.className = 'msg';
      try { d.value = await AL.invoke('set_dial', { id: d.id, value: +b.dataset.cool || null }); m.textContent = d.value ? 'Uygulandı. Sıcaklığın düşmesi bir iki dakika sürer.' : 'Sınır kalktı.'; } catch (e) { m.textContent = String(e); m.classList.add('msg--bad'); }
      draw();
    }));
    let top = 5000;
    const speed = async () => { const v = await AL.invoke('cpu_speed').catch(() => null); if (!v) { $('#mhz').textContent = 'Okunamadı'; return; } top = Math.max(top, v); $('#mhz').textContent = AL.num(v / 1000, 2) + ' GHz'; $('#mhzbar').innerHTML = AL.bar(100 * v / top); setTimeout(() => { if (box.isConnected) speed(); }, 1500); };
    draw(); speed();
  }

  AL.pages.bench = async (main, arg) => {
    const [all, dials] = await Promise.all([AL.invoke('list_tweaks'), AL.invoke('dials')]);
    if (AL.general().showRisky) sealOpen = true;
    if (all.some(t => t.id === arg && t.shelf === 'red')) sealOpen = true;
    main.innerHTML = `<h1>Tweak Tezgâhı</h1><p class="intro">Her değişiklik önce Tamirci Günlüğü'ne yazılır, sonra uygulanır.</p><div id="trials"></div>
      ${SHELVES.map(([id, name, note]) => {
        const list = `<ul class="tweaks">${all.filter(t => t.shelf === id).map(card).join('')}</ul>`;
        return `<section class="rack rack--${id}"><h2>${name}</h2><p>${note}</p>${id === 'red'
          ? `<div class="seal"${sealOpen ? ' data-open' : ''}><button class="btn seal-btn">Riskli ayarları göster</button><div class="sealed"${sealOpen ? '' : ' inert'}>${list}</div></div>` : list}</section>${id === 'green' && dials.cool ? cool(dials.cool) : ''}`;
      }).join('')}`;
    if (dials.cool) wireCool(main, dials.cool);
    const sync = async trials => {
      const now = await AL.invoke('list_tweaks');
      $$('.tweak', main).forEach(li => { const t = all.find(x => x.id === li.dataset.id), n = now.find(x => x.id === t.id), note = AL.trialNote(trials.find(x => x.id === t.id && x.kept != null)), p = li.querySelector('.tested'); t.on = n.on; li.querySelector('.lever').setAttribute('aria-checked', String(n.on === true)); p.textContent = note; p.hidden = !note; });
    };
    await AL.trials(main.querySelector('#trials'), 'Süren testler', t => !t.id.startsWith('cores@'), sync);

    main.querySelector('.seal-btn').addEventListener('click', e => {
      sealOpen = true;
      const seal = e.target.closest('.seal');
      seal.dataset.open = '';
      seal.querySelector('.sealed').inert = false;
      seal.querySelector('.lever').focus();
    });

    $$('.lever', main).forEach(b => b.addEventListener('click', async () => {
      const li = b.closest('.tweak'), t = all.find(x => x.id === li.dataset.id), msg = li.querySelector('.msg'), want = !t.on;
      if (main.querySelector('.lever[aria-busy]')) return;
      if (want && t.shelf === 'red' && !await AL.risky({ ...t, cost: t.cost + (t.anticheat ? ' Valorant ve FACEIT gibi oyunlar açılmayabilir.' : '') })) return;
      b.setAttribute('aria-busy', 'true');
      msg.className = 'msg';
      msg.textContent = t.admin ? 'Windows izin istiyor…' : '';
      let error = '';
      try { await AL.invoke('set_tweak', { id: t.id, on: want }); } catch (e) { error = String(e); }
      // Ask Windows again instead of trusting the click.
      const now = (await AL.invoke('list_tweaks')).find(x => x.id === t.id);
      t.on = now.on;
      if (!error && t.restart) restartNeeded.add(t.id);
      b.removeAttribute('aria-busy');
      b.setAttribute('aria-checked', String(t.on === true));
      msg.textContent = error || (t.restart ? 'Yeniden başlatınca geçerli olur.' : '');
      msg.classList.toggle('msg--bad', !!error);
    }));
  };
})();
