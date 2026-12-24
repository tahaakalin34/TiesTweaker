/* "Oyun ekle": type a name and pick the program. Only real programs are listed, never shortcuts. */
(function () {
  const { $, $$, esc } = AL, faces = new Map();
  const plain = s => s.toLocaleLowerCase(LANG.code).normalize('NFD').replace(/[\u0300-\u036f]/g, '').replace(/ı/g, 'i').replace(/[^\p{L}\p{N}]+/gu, ' ').trim(), tight = s => s.replace(/ /g, '');
  /** Name first, then folder. "rocketleague", "rocket league" and "rock lea" all find it. */
  function rank(p, words, joined) {
    const n = p.n, t = p.t, more = p.listed ? 25 : 0; // what Windows lists as a program goes before loose files
    if (t === joined) return 100 + more; if (t.startsWith(joined)) return 80 + more;
    if (words.every(w => n.split(' ').some(x => x.startsWith(w)))) return 60 + more; if (t.includes(joined)) return 50 + more;
    return words.every(w => t.includes(w) || p.p.includes(w)) ? 20 : 0;
  }
  /** Resolves with the id of the added game, or null. */
  AL.findGame = known => new Promise(done => {
    const have = new Set(known.map(g => g.exe.toLowerCase())), d = document.createElement('dialog'); d.className = 'ask seek-game'; d.setAttribute('aria-label', T('Oyun ekle'));
    d.innerHTML = `<input type="search" placeholder="${T`Oyunun ya da programın adını yaz`}" aria-label="${T`Oyunun ya da programın adı`}" spellcheck="false" autocomplete="off" role="combobox" aria-expanded="true" aria-controls="found"><ul class="found" id="found" role="listbox" aria-label="${T`Programlar`}"></ul><div class="seek-foot"><span role="status"></span><button type="button" class="btn btn--sm" data-browse>${T`Dosyadan seç`}</button></div>`;
    document.body.append(d);
    const box = $('.found', d), input = $('input', d), state = $('[role=status]', d); let all = [], hits = [], at = 0, deep = true, result = null;
    const listed = new Set(), folder = e => e.slice(0, e.lastIndexOf('\\') + 1).toLowerCase(), file = e => e.slice(e.lastIndexOf('\\') + 1).toLowerCase();
    // The same program again in a version folder below itself is left out.
    const take = (list, first) => { if (first) list.forEach(p => listed.add(p.exe)); const top = list.filter(p => listed.has(p.exe)).map(p => [folder(p.exe), file(p.exe)]); all = list.filter(p => !top.some(([d, f]) => file(p.exe) === f && folder(p.exe) !== d && folder(p.exe).startsWith(d))).map(p => ({ ...p, listed: listed.has(p.exe), n: plain(p.name), t: tight(plain(p.name)), p: plain(p.exe) })); };
    async function face(li, p) {
      if (!faces.has(p.exe)) faces.set(p.exe, AL.invoke('program_face', { exe: p.exe }).catch(() => null));
      const f = await faces.get(p.exe); if (!f || !li.isConnected) return;
      if (f.icon) { const i = new Image(); i.alt = ''; i.src = f.icon; $('.face', li).replaceChildren(i); }
      const stem = p.exe.split('\\').pop().slice(0, -4); if (f.name && p.name === stem && plain(f.name) !== p.n) $('b', li).textContent = `${f.name} (${stem})`;
    }
    function draw() {
      const q = plain(input.value), words = q.split(' ').filter(Boolean), keep = hits[at] && hits[at].exe;
      hits = (q ? all.map(p => [rank(p, words, tight(q)), p]).filter(x => x[0]).sort((a, b) => b[0] - a[0] || a[1].name.length - b[1].name.length).map(x => x[1]) : all.filter(p => !have.has(p.exe.toLowerCase()))).slice(0, 40);
      at = Math.max(0, hits.findIndex(p => p.exe === keep));
      box.innerHTML = hits.length ? hits.map((p, i) => `<li role="option" id="hit${i}" aria-selected="${i === at}" data-i="${i}"><i class="face">${esc(p.name[0])}</i><span><b>${esc(p.name)}</b><small><bdi>${esc(p.exe)}</bdi></small></span>${have.has(p.exe.toLowerCase()) ? `<span class="badge">${T`Listede`}</span>` : ''}</li>`).join('') : `<li class="none">${deep ? T('Klasörlere bakılıyor…') : q ? T('Bu isimde bir program yok. "Dosyadan seç" ile kendin göster.') : T('Program bulunamadı.')}</li>`;
      input.setAttribute('aria-activedescendant', hits.length ? 'hit' + at : '');
      $$('[data-i]', box).slice(0, 14).forEach(li => face(li, hits[li.dataset.i]));
    }
    const mark = i => { if (!hits.length) return; at = (i + hits.length) % hits.length; $$('[data-i]', box).forEach((li, k) => { li.setAttribute('aria-selected', String(k === at)); if (k === at) { li.scrollIntoView({ block: 'nearest' }); face(li, hits[k]); } }); input.setAttribute('aria-activedescendant', 'hit' + at); };
    async function add(exe) { try { const id = await AL.invoke('add_game', { exe }); if (id) { result = id; d.close(); } } catch (e) { state.textContent = String(e); } }
    input.addEventListener('input', () => { at = 0; hits = []; draw(); });
    input.addEventListener('keydown', e => { if (e.key === 'ArrowDown' || e.key === 'ArrowUp') { e.preventDefault(); mark(at + (e.key === 'ArrowDown' ? 1 : -1)); } if (e.key === 'Enter' && hits[at]) { e.preventDefault(); add(hits[at].exe); } });
    box.addEventListener('pointermove', e => { const li = e.target.closest('[data-i]'); if (li && +li.dataset.i !== at) { at = +li.dataset.i; $$('[data-i]', box).forEach((x, k) => x.setAttribute('aria-selected', String(k === at))); } });
    box.addEventListener('scroll', () => { const b = box.getBoundingClientRect(); $$('[data-i]', box).forEach(li => { const r = li.getBoundingClientRect(); if (r.bottom > b.top && r.top < b.bottom) face(li, hits[li.dataset.i]); }); });
    box.addEventListener('click', e => { const li = e.target.closest('[data-i]'); if (li) add(hits[li.dataset.i].exe); });
    $('[data-browse]', d).addEventListener('click', async e => { e.target.disabled = true; await add(null); e.target.disabled = false; });
    d.addEventListener('click', e => { if (e.target === d) d.close(); });
    d.addEventListener('close', () => { d.remove(); done(result); });
    d.showModal(); input.focus(); draw(); state.textContent = T('Klasörlere bakılıyor…');
    (async () => {
      take(await AL.invoke('find_programs', { deep: false }).catch(() => []), true); if (!d.isConnected) return; draw();
      take(await AL.invoke('find_programs', { deep: true }).catch(() => [])); if (!d.isConnected) return; deep = false; draw(); state.textContent = T`${all.length} program bulundu`;
    })();
  });
})();
