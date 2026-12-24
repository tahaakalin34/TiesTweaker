/* Volumes that hold while a game runs: used on a game's page and, for every game, in Settings. */
(function () {
  const { $, $$, esc } = AL, GAME = '@game';
  const nice = k => k === GAME ? T('Oyunun kendisi') : k.replace(/\.exe$/i, '').replace(/^./, c => c.toLocaleUpperCase(LANG.code));
  /** box: where it lives. sounds: what is saved. save(new) must answer with a promise. */
  AL.mix = (box, sounds, save, note = '') => {
    let list = { ...sounds }, open = [], timer, msg = '';
    const label = k => LANG.of((open.find(c => c.name.toLowerCase() === k.toLowerCase()) || {}).label || nice(k));
    const put = async next => { list = next; try { await save(list); msg = ''; } catch (e) { msg = String(e); } draw(); };
    function draw() {
      const keys = Object.keys(list), free = [GAME, ...open.map(c => c.name)].filter((k, i, a) => a.findIndex(x => x.toLowerCase() === k.toLowerCase()) === i && !keys.some(x => x.toLowerCase() === k.toLowerCase()));
      box.innerHTML = `${keys.length ? `<ul class="rows mixer">${keys.map(k => `<li><div><h3>${esc(k === GAME ? nice(k) : label(k))}</h3></div><div class="range-row"><input type="range" min="0" max="100" step="5" value="${list[k]}" data-mix="${esc(k)}" aria-label="${T`${esc(label(k))} sesi`}"><output>${T`%${list[k]}`}</output></div><button type="button" class="btn btn--sm" data-out="${esc(k)}" aria-label="${T`${esc(label(k))} çıkar`}">${T`Çıkar`}</button></li>`).join('')}</ul>` : `<p class="empty">${note || T('Henüz program yok.')}</p>`}
        <div class="bar"><select aria-label="${T`Program ekle`}"><option value="">${T`Program ekle`}</option>${free.map(k => `<option value="${esc(k)}">${esc(k === GAME ? nice(k) : label(k))}</option>`).join('')}</select>${open.length ? `<button type="button" class="btn btn--sm" data-now>${T`Şu anki sesleri al`}</button>` : ''}</div><p class="msg msg--bad" role="status">${esc(msg)}</p>`;
      $('select', box).addEventListener('change', e => { const k = e.target.value; if (k) put({ ...list, [k]: Math.round(((open.find(c => c.name === k) || { volume: 1 }).volume) * 20) * 5 }); });
      $$('[data-mix]', box).forEach(r => r.addEventListener('input', () => { r.nextElementSibling.textContent = T`%${r.value}`; list = { ...list, [r.dataset.mix]: +r.value }; clearTimeout(timer); timer = setTimeout(() => save(list).catch(e => { msg = String(e); draw(); }), 250); }));
      $$('[data-out]', box).forEach(b => b.addEventListener('click', () => { const n = { ...list }; delete n[b.dataset.out]; put(n); }));
      const now = $('[data-now]', box); if (now) now.addEventListener('click', () => put({ ...list, ...Object.fromEntries(open.map(c => [Object.keys(list).find(k => k.toLowerCase() === c.name.toLowerCase()) || c.name, Math.round(c.volume * 100)])) }));
    }
    draw(); AL.invoke('mixer').then(m => { open = m; draw(); }).catch(() => {});
  };
})();
