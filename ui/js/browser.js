/* The browser's bar. Pages are separate views that this page can steer but not look into. */
(function () {
  const { $, $$, esc } = AL;
  let v = { tabs: [], active: '' }, typing = false;
  const go = (action, value = null) => AL.invoke('web_do', { action, value }).catch(e => { $('#state').textContent = String(e); setTimeout(draw, 4000); });
  function draw() {
    const now = v.tabs.find(t => t.label === v.active);
    document.body.classList.toggle('big', v.big);
    $('#tabs').innerHTML = v.tabs.map(t => `<div class="wtab${t.label === v.active ? ' on' : ''}${t.loading ? ' busy' : ''}"><button type="button" role="tab" aria-selected="${t.label === v.active}" data-tab="${t.label}" title="${esc(t.title)}">${esc(t.title)}</button><button type="button" data-close="${t.label}" aria-label="${T`${esc(t.title)} sekmesini kapat`}"><svg viewBox="0 0 10 10" aria-hidden="true"><path d="M1 1l8 8M9 1l-8 8"/></svg></button></div>`).join('');
    const a = $('#addr'); if (!typing) a.value = now && !now.url.startsWith('https://duckduckgo.com/?q=') ? now.url : '';
    const b = $('#block'), off = now && now.plain;
    b.setAttribute('aria-pressed', String(v.block && !off)); b.disabled = !!off; b.title = T('Engelleyici: uBlock Origin Lite');
    $('span', b).textContent = off ? T('Spotify\'da engelleyici kapalı') : v.block ? T('Reklamlar engelleniyor') : T('Reklam engelleme kapalı');
    $('#state').textContent = v.blocker;
  }
  const showMark = () => { $('.mark').innerHTML = AL.mark(document.documentElement.dataset.theme); };
  document.addEventListener('click', e => {
    const b = e.target.closest('button'); if (!b) return;
    if (b.dataset.tab) go('select', b.dataset.tab);
    else if (b.dataset.close) go('close', b.dataset.close);
    else if (b.id === 'block') go('block', v.block ? 'off' : 'on');
    else if (b.dataset.do === 'new') go('new').then(() => $('#addr').focus());
    else if (b.dataset.do) go(b.dataset.do);
  });
  const a = $('#addr');
  a.addEventListener('focus', () => { typing = true; a.select(); });
  a.addEventListener('blur', () => { typing = false; draw(); });
  $('#row').addEventListener('submit', e => { e.preventDefault(); const t = a.value; a.blur(); go('go', t); });
  AL.on('web', x => { v = x; draw(); });
  AL.invoke('web_state').then(x => { v = x; draw(); });
  addEventListener('look', showMark); showMark();
})();
