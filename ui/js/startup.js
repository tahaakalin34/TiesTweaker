/* Açılış Programları: everything that starts with Windows, one switch each. Nothing is uninstalled or deleted. */
(function () {
  const { $, $$, esc } = AL;
  const FROM = { run: '', dir: T('Başlangıç klasörü'), app: T('Mağaza uygulaması') };
  AL.pages.startup = async main => {
    const all = await AL.invoke('startup_list'); let q = '';
    main.innerHTML = `<h1>${T`Açılış Programları`}</h1><p class="intro">${T`Kapattığın program silinmez, sadece Windows'la birlikte açılmaz. İstediğinde yine kendin açarsın.`}</p>
      <section class="card stage"><div id="bootsum"></div></section>
      <div class="bar"><input type="search" id="q" placeholder="${T`Program ara`}" aria-label="${T`Program ara`}"></div><div id="lists"></div>`;
    const sum = () => { const on = all.filter(i => i.on), mb = on.reduce((s, i) => s + i.mb, 0);
      $('#bootsum', main).innerHTML = `<dl class="nums"><div><dt>${T`Windows'la açılan`}</dt><dd>${on.length}</dd></div><div><dt>${T`Kapalı`}</dt><dd>${all.length - on.length}</dd></div><div><dt>${T`Açılanların tuttuğu RAM`}</dt><dd>${AL.mb(mb)}</dd></div></dl>${AL.bar(all.length ? 100 * on.length / all.length : 0, on.length > 8)}`; };
    const row = i => `<li data-i="${esc(i.id)}"><span class="face" aria-hidden="true"><i>${esc((i.name[0] || '?').toLocaleUpperCase(LANG.code))}</i></span><div><h3>${esc(i.name)}</h3><p>${esc([i.maker, FROM[i.id.split(':')[0]]].filter(Boolean).join(' · ') || T('Yayıncısı belirtilmemiş'))}</p>${i.note ? `<p>${esc(i.note)}</p>` : ''}${i.admin ? `<p class="tags"><span class="badge">${T`Yönetici izni`}</span></p>` : ''}<p class="msg" role="status"></p></div><span class="n">${i.mb >= 1 ? AL.mb(i.mb) : ''}</span>${AL.sw(T`${i.name} Windows'la açılsın`, i.on, 'data-sw')}</li>`;
    function draw() {
      const list = all.filter(i => `${i.name} ${i.maker || ''}`.toLocaleLowerCase(LANG.code).includes(q)), part = (title, note, l) => l.length ? `<section class="rack"><h2>${title}</h2><p>${note}</p><ul class="rows boot">${l.map(row).join('')}</ul></section>` : '';
      $('#lists', main).innerHTML = part(T('Windows\'la açılanlar'), T('Tanımadığını kapatmadan önce adını aratabilirsin.'), list.filter(i => i.on)) + part(T('Kapalı olanlar'), T('Bunlar sen açmadan başlamaz.'), list.filter(i => !i.on)) || `<div class="card empty">${T`Bu isimde bir program yok.`}</div>`;
      faces();
    }
    async function faces() {
      const wait = $$('[data-i]', main);
      const next = async () => { for (let li; (li = wait.shift());) { const src = await AL.invoke('startup_icon', { id: li.dataset.i }).catch(() => null); if (src) { const i = new Image(); i.alt = ''; i.src = src; $('.face', li).replaceChildren(i); } } };
      await Promise.all([next(), next(), next()]);
    }
    $('#q', main).addEventListener('input', e => { q = e.target.value.trim().toLocaleLowerCase(LANG.code); draw(); });
    $('#lists', main).addEventListener('click', async e => {
      const b = e.target.closest('[data-sw]'); if (!b || b.getAttribute('aria-busy')) return;
      const li = b.closest('li'), i = all.find(x => x.id === li.dataset.i), msg = $('.msg', li);
      if (i.on && i.care && !await AL.ask(T`${i.name} kapansın mı?`, i.note, T('Yine de kapat'))) return;
      b.setAttribute('aria-busy', 'true'); msg.className = 'msg'; msg.textContent = i.admin ? T('Windows izin istiyor…') : '';
      try { i.on = await AL.invoke('startup_set', { id: i.id, on: !i.on }); msg.textContent = i.on ? T('Bundan sonra Windows\'la açılacak.') : T('Bir dahaki açılışta başlamayacak. Şu an açıksa açık kalır.'); } catch (x) { msg.textContent = String(x); msg.classList.add('msg--bad'); }
      b.removeAttribute('aria-busy'); b.setAttribute('aria-checked', String(i.on)); sum(); // the row stays where it is, so a second thought is one click away
    });
    sum(); draw();
  };
})();
