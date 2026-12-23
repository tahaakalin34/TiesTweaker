/* Kanıt Makinesi: measure before, change something, measure after, compare. */
(function () {
  const { $, $$, esc } = AL;
  const n = (v, d = 0) => Number(v).toLocaleString('tr-TR', { maximumFractionDigits: d, minimumFractionDigits: d });
  const when = t => new Date(t).toLocaleString('tr-TR', { day: 'numeric', month: 'short', hour: '2-digit', minute: '2-digit' });
  const name = r => r.note || when(r.at);
  let busy = null; // survives page changes: { game, seconds, delay, started }

  /** Both numbers must beat the noise limit, otherwise we say so instead of celebrating luck. */
  AL.verdict = (a, b, limit) => {
    const avg = 100 * (b.avgFps / a.avgFps - 1), low = 100 * (b.low1 / a.low1 - 1), up = avg >= limit || low >= limit, down = avg <= -limit || low <= -limit;
    return { avg, low, text: up && down ? 'Karışık sonuç' : up ? 'İşe yaradı' : down ? 'Kötüleşti' : 'Fark yok', tone: up && !down ? 'ok' : down && !up ? 'bad' : 'warn' };
  };
  function graph(runs) {
    const top = Math.max(20, ...runs.map(r => [...r.graph].sort((x, y) => x - y)[Math.floor(r.graph.length * .98)] || 0)) * 1.15, W = 720, H = 84, N = 180;
    // Each line is the slowest frame of its slice, so a stutter can never be averaged away.
    const bars = r => { const g = r.graph, k = Math.min(N, g.length); return Array.from({ length: k }, (_, i) => Math.max(...g.slice(Math.floor(i * g.length / k), Math.max(Math.floor((i + 1) * g.length / k), Math.floor(i * g.length / k) + 1)))).map((v, i) => `M${(i * W / k).toFixed(2)} ${H}v-${(Math.min(v, top) * H / top).toFixed(1)}`).join(''); };
    return `<figure class="ft">${runs.map((r, i) => `<svg viewBox="0 0 ${W} ${H}" preserveAspectRatio="none" role="img" aria-label="Kare süreleri: ${esc(name(r))}"><path class="${i === runs.length - 1 ? 'new' : 'old'}" d="${bars(r)}"/></svg>`).join('')}
      <figcaption><span>Kare süresi, üst sınır ${n(top)} ms. Kısa çizgi hızlı kare, uzun çizgi takılma demek.</span>${runs.length > 1 ? `<span class="key old">${esc(name(runs[0]))}</span><span class="key new">${esc(name(runs[1]))}</span>` : ''}</figcaption></figure>`;
  }
  const limitText = r => r.gpuShare == null ? '' : r.gpuShare > .9 ? 'Sınırlayan ekran kartı: grafik ayarını düşürmek FPS verir.' : 'Sınırlayan işlemci ya da bir FPS kilidi: grafik ayarını düşürmek pek fark ettirmez.';
  function compare(a, b) {
    const v = AL.verdict(a, b, AL.measure().limit), pct = x => `<span class="${x >= 0 ? 'up' : 'down'}">${x >= 0 ? '+' : '−'}%${n(Math.abs(x), 1)}</span>`;
    const added = b.tweaks.filter(t => !a.tweaks.includes(t)), gone = a.tweaks.filter(t => !b.tweaks.includes(t));
    const cell = (label, x, y, p) => `<div><dt>${label}</dt><dd>${x} <i>→</i> ${y}</dd><small>${p}</small></div>`;
    return `<div class="card verdict"><div class="stamp stamp--${v.tone}">${v.text}</div><h2>${esc(name(a))} ile ${esc(name(b))}</h2>
      <dl class="nums">${cell('Ortalama FPS', n(a.avgFps), n(b.avgFps), pct(v.avg))}${cell('En kötü %1', n(a.low1), n(b.low1), pct(v.low))}${cell('Dakikada takılma', n(a.stutters, 1), n(b.stutters, 1), '')}</dl>${graph([a, b])}
      <p>${added.length || gone.length ? `Arada değişen: ${[...added.map(t => esc(t) + ' (açıldı)'), ...gone.map(t => esc(t) + ' (kapandı)')].join(', ')}.` : 'İki ölçümde de Ties Tweaker ayarları aynıydı.'} %${n(AL.measure().limit)} altındaki farkı şans sayıyoruz. Emin olmak için iki durumu da birkaç kez, oyunun aynı yerinde ölç.</p></div>`;
  }

  AL.pages.proof = async (main, want) => {
    const [games, all] = await Promise.all([AL.invoke('list_games'), AL.invoke('runs')]);
    const list = games.filter(g => !g.hidden || g.id === want).sort((a, b) => b.running - a.running);
    let id = (list.find(g => g.id === want) || list.find(g => g.running) || list.find(g => all.some(r => r.game === g.id)) || list[0] || {}).id, m = AL.measure();
    main.innerHTML = `<h1>Kanıt Makinesi</h1><p class="intro">Önce ölç, ayarı değiştir, tekrar ölç. İşe yarayıp yaramadığını rakam söylesin.</p>
      <div class="card measure"><div class="field"><label class="label" for="pg">Oyun</label><select id="pg">${list.map(g => `<option value="${esc(g.id)}"${g.id === id ? ' selected' : ''}>${esc(g.name)}${g.running ? ' (açık)' : ''}</option>`).join('')}</select></div>
        <div class="field"><label class="label" for="pn">Etiket</label><input type="text" id="pn" maxlength="60" placeholder="Örnek: HAGS açık"></div>
        <div class="field"><span class="label">Süre</span><div class="pick" role="group" aria-label="Süre">${[30, 60, 120].map(s => `<button type="button" data-s="${s}" aria-pressed="${s === m.seconds}">${s} sn</button>`).join('')}</div></div>
        <button class="btn btn--primary" id="go">Ölçümü başlat</button><p class="msg" role="status" id="pm"></p></div><div id="res"></div>`;
    const msg = (t, bad) => { const p = $('#pm', main); p.textContent = t; p.classList.toggle('msg--bad', !!bad); };
    let pickA = null, pickB = null;
    function results() {
      const rs = all.filter(r => r.game === id).sort((a, b) => b.at - a.at);
      if (!rs.some(r => r.id === pickB)) pickB = rs[0] && rs[0].id;
      if (!rs.some(r => r.id === pickA) || pickA === pickB) pickA = (rs.find(r => r.id !== pickB) || {}).id;
      const a = rs.find(r => r.id === pickA), b = rs.find(r => r.id === pickB);
      $('#res', main).innerHTML = !rs.length ? '<div class="card empty">Bu oyunda henüz ölçüm yok. Oyunu aç, ölçümü başlat, izin penceresini onayla ve oyuna dön. Windows bu izni kare sürelerini okuyabilmemiz için istiyor.</div>'
        : `${a ? compare(a, b) : `<div class="card verdict"><h2>${esc(name(b))}</h2><dl class="nums"><div><dt>Ortalama FPS</dt><dd>${n(b.avgFps)}</dd></div><div><dt>En kötü %1</dt><dd>${n(b.low1)}</dd></div><div><dt>Dakikada takılma</dt><dd>${n(b.stutters, 1)}</dd></div></dl>${graph([b])}</div>`}
          <p class="note">${limitText(b)}</p><h2 class="gap">Ölçümler</h2><div class="scroll"><table class="runs"><thead><tr><th>Önce</th><th>Sonra</th><th>Etiket</th><th>Ort. FPS</th><th>En kötü %1</th><th>Süre</th><th></th></tr></thead><tbody>${rs.map(r => `<tr><td><input type="radio" name="a" value="${r.id}" aria-label="Önce: ${esc(name(r))}"${r.id === pickA ? ' checked' : ''}></td><td><input type="radio" name="b" value="${r.id}" aria-label="Sonra: ${esc(name(r))}"${r.id === pickB ? ' checked' : ''}></td>
            <td>${esc(r.note || 'Etiketsiz')}<small>${when(r.at)}</small></td><td>${n(r.avgFps)}</td><td>${n(r.low1)}</td><td>${n(r.seconds)} sn</td><td><button class="btn btn--sm" data-del="${r.id}">Sil</button></td></tr>`).join('')}</tbody></table></div>`;
      $$('input[type=radio]', main).forEach(x => x.addEventListener('change', () => { if (x.name === 'a') { pickA = +x.value; if (pickA === pickB) pickB = (rs.find(r => r.id !== pickA) || {}).id; } else { pickB = +x.value; } results(); }));
      $$('[data-del]', main).forEach(x => x.addEventListener('click', async () => { try { await AL.invoke('delete_run', { id: +x.dataset.del }); all.splice(all.findIndex(r => r.id === +x.dataset.del), 1); results(); } catch (e) { msg(String(e), true); } }));
    }
    results();
    $('#pg', main).addEventListener('change', e => { id = e.target.value; results(); });
    $$('[data-s]', main).forEach(b => b.addEventListener('click', () => { AL.store.set('measure', { ...AL.measure(), seconds: +b.dataset.s }); m = AL.measure(); $$('[data-s]', main).forEach(x => x.setAttribute('aria-pressed', String(x === b))); }));
    const lock = () => { $('#go', main).disabled = !!busy; if (busy) msg(`İzin penceresini onayla ve oyuna dön. ${busy.delay} saniye sonra başlar, ${busy.seconds} saniye sürer.`); };
    lock();
    $('#go', main).addEventListener('click', async () => {
      if (!id) return msg('Önce Oyunlar sayfasından bir oyun ekle.', true);
      busy = { seconds: m.seconds, delay: m.delay }; lock();
      let error = '';
      try { const r = await AL.invoke('measure_game', { id, delay: m.delay, seconds: m.seconds, note: $('#pn', main).value.trim() }); all.push(r); pickB = r.id; pickA = null; results(); AL.toast(`Ölçüm bitti: ortalama ${n(r.avgFps)} FPS`); } catch (e) { error = String(e); }
      busy = null; $('#go', main).disabled = false; msg(error, true);
    });
  };
})();
