/* Tamirci Günlüğü: every change we made, newest first. */
(function () {
  const { $$, esc } = AL;
  const STATUS = { applied: T('Yürürlükte'), undone: T('Geri alındı'), kept: T('Sonradan değişmiş'), failed: T('Uygulanamadı'), pending: T('Yarım kaldı') };
  AL.pages.log = async main => {
    const list = await AL.invoke('log');
    const live = list.filter(e => e.undoable);
    main.innerHTML = `<h1>${T`Tamirci Günlüğü`}</h1>
      <p class="intro">${list.length ? T('Geri al dediğinde ayar, biz dokunmadan önceki değerine döner.') : T('Henüz hiçbir ayara dokunulmadı. Tezgâhta bir şalter çevirince kaydı buraya düşer.')}</p>
      ${live.length > 1 ? `<button class="btn" id="undoAll">${T`Hepsini geri al (${live.length})`}</button>` : ''}<p class="msg msg--bad" role="status" id="logMsg"></p>
      ${list.length ? `<ul class="ledger">${list.map(e => `<li class="is-${e.status}"><time>${new Date(e.at).toLocaleString(LANG.locale, { day: 'numeric', month: 'short', hour: '2-digit', minute: '2-digit' })}</time>
        <span><b>${esc(e.title)}</b>${e.detail ? ': ' + esc(e.detail) : e.on ? '' : T(': devreden çıkarıldı')}${e.session ? ` <small class="muted">${T`${esc(e.session)} profili`}</small>` : ''}</span><span class="badge">${STATUS[e.status]}</span>
        ${e.undoable ? `<button class="btn btn--sm" data-undo="${e.id}">${T`Geri al`}</button>` : '<i></i>'}</li>`).join('')}</ul>` : ''}`;
    async function undo(ids, whole) {
      $$('button', main).forEach(b => b.disabled = true);
      const errors = [], tried = new Set();
      while (ids.length) {
        for (const entry of ids) { tried.add(entry); try { await AL.invoke('undo', { entry }); } catch (e) { errors.push(String(e)); } }
        // Behind an undone change there may be an older one of the same setting.
        ids = whole ? (await AL.invoke('log')).filter(e => e.undoable && !tried.has(e.id)).map(e => e.id) : [];
      }
      await AL.pages.log(main);
      main.querySelector('#logMsg').textContent = [...new Set(errors)].join('. ');
    }
    $$('[data-undo]', main).forEach(b => b.addEventListener('click', () => undo([+b.dataset.undo])));
    const all = main.querySelector('#undoAll');
    if (all) all.addEventListener('click', () => undo(live.map(e => e.id), true));
  };
})();
