/* The receipt in the corner after a game. Prints itself, waits a while, leaves. The mouse holds it. */
(async function () {
  const { $ } = AL, box = $('#slip');
  let timer, model, id;
  const leave = async () => { clearTimeout(timer); document.body.classList.add('leaving'); await new Promise(r => setTimeout(r, AL.reduce ? 0 : 260)); AL.invoke('receipt_close'); };
  const wait = s => { clearTimeout(timer); timer = setTimeout(leave, s * 1000); };
  async function show(n) {
    id = n; const d = await AL.invoke('sessions_list'), s = d.list.find(x => x.id === id);
    if (!s) return AL.invoke('receipt_close');
    const alarm = d.alarms.find(a => !a.measured && a.id === id);
    model = AL.slip(s, d.list, alarm);
    box.className = ''; box.innerHTML = AL.slipHTML(model) + `<div class="bar"><button type="button" class="btn btn--sm btn--primary" id="open">${T`Ayrıntı`}</button><button type="button" class="btn btn--sm" id="save">${T`PNG kaydet`}</button><button type="button" class="btn btn--sm" id="close">${T`Kapat`}</button></div>`;
    $('#open').addEventListener('click', () => AL.invoke('receipt_open', { id })); $('#close').addEventListener('click', leave);
    $('#save').addEventListener('click', async e => { const b = e.target; b.disabled = true; try { await AL.slipSave(model, false); b.textContent = T('Kaydedildi'); } catch (x) { b.textContent = T('Kaydedilemedi'); b.title = String(x); } wait(8); });
    await Promise.race([document.fonts.ready, new Promise(r => setTimeout(r, 1200))]);
    // The window is exactly as tall as the receipt, so it covers nothing else on the desktop.
    await AL.invoke('receipt_ready', { height: Math.ceil(document.body.scrollHeight) });
    box.className = 'printing'; wait(alarm ? 30 : 16);
  }
  document.body.addEventListener('pointerenter', () => clearTimeout(timer)); document.body.addEventListener('pointerleave', () => wait(6));
  addEventListener('keydown', e => { if (e.key === 'Escape') leave(); });
  AL.on('next', show);
  const first = await AL.invoke('receipt_ready', { height: null });
  if (first == null) AL.invoke('receipt_close'); else show(first);
})();
