/* Seans Fişleri and Düşüş Alarmı. */
(function () {
  const { $, $$, esc, num } = AL, when = t => new Date(t).toLocaleString('tr-TR', { day: 'numeric', month: 'short', hour: '2-digit', minute: '2-digit' }), date = t => new Date(t).toLocaleDateString('tr-TR', { day: 'numeric', month: 'long' });
  const slow = a => a.percent <= a.lowPercent / 1.5;

  /** Says what is slow, against what, and what changed. Never says why: it cannot know. */
  AL.alarmHTML = (a, name) => {
    const what = a.measured ? 'ölçüm' : 'seans', last = a.measured ? 'ölçümde' : 'seansta', main = slow(a);
    const cell = (label, was, is, p) => `<div><dt>${label}</dt><dd>${num(was)} <i>→</i> ${num(is)}</dd><small class="${p < 0 ? 'down' : 'up'}">${p < 0 ? '−' : '+'}%${num(Math.abs(p))}</small></div>`;
    return `<section class="card drop" data-alarm="${esc(a.game)}"><h2>${esc(name)} ${main ? `normalden %${num(-a.percent)} yavaş` : 'normalden çok takılıyor'}</h2>
      <p>Önceki ${a.count} ${what} ile karşılaştırdık. ${a.times > 1 ? `Üst üste ${a.times}. kez böyle.` : `Şimdilik sadece son ${last} böyle, bir kez daha oyna, emin olalım.`}</p>
      <dl class="nums">${cell('Genelde alınan FPS', a.usual, a.now, a.percent)}${cell('En kötü %1', a.lowUsual, a.lowNow, a.lowPercent)}</dl>
      ${a.changes.length ? `<h3>${date(a.goodAt)} gününden beri değişenler</h3><ul class="changed">${a.changes.map(c => `<li><b>${esc(c.what)}</b>${c.to ? `<span>${c.from ? `${esc(c.from)} <i>→</i> ` : ''}${esc(c.to)}</span>` : ''}</li>`).join('')}</ul><p class="note">Sebep bunlardan biri olabilir ama kesin değil. Oyunun grafik ayarı, harita ya da sunucu da FPS'i değiştirir.</p>`
        : '<p class="note">Bizim görebildiğimiz hiçbir şey değişmemiş. Oyunun grafik ayarına, haritaya ve bilgisayarın havalandırmasına bak.</p>'}
      <div class="bar"><a class="btn btn--sm" href="${a.measured ? `#proof/${encodeURIComponent(a.game)}` : `#sessions/${a.id}`}">${a.measured ? 'Ölçümü gör' : 'Fişi gör'}</a>${a.changes.some(c => c.what.includes('sürücüsü')) ? '<a class="btn btn--sm" href="#hardware">Sürücü sayfası</a>' : ''}<button type="button" class="btn btn--sm" data-accept="${a.at}">Artık normali bu</button></div></section>`;
  };
  AL.wireAlarms = (root, after) => $$('[data-accept]', root).forEach(b => b.addEventListener('click', async () => { b.disabled = true; try { await AL.invoke('alarm_accept', { game: b.closest('[data-alarm]').dataset.alarm, at: +b.dataset.accept }); AL.alarmDot(); after(); } catch (e) { b.disabled = false; AL.toast(String(e)); } }));
  /** A mark on the menu while an alarm is open. */
  AL.alarmDot = async list => { try { const n = (list || (await AL.invoke('sessions_list')).alarms).length, a = $('#nav a[href="#sessions"]'); a.classList.toggle('has-alarm', n > 0); a.title = n ? `Seans Fişleri, ${n} düşüş alarmı` : 'Seans Fişleri'; } catch (e) {} };

  /** The FPS permission, explained the same way on this page and in Settings. */
  AL.fpsText = a => a.wanted && a.state === 'ready' ? ['Fişte FPS', 'Açık. Oyun boyunca kareler Windows\'un olay kaydından sayılır, oyuna kod sokulmaz.', 'Kapat']
    : a.wanted && a.state === 'wait' ? ['Fişte FPS', 'İzin verildi. Windows\'tan çıkış yapıp tekrar girince ya da bilgisayarı yeniden başlatınca saymaya başlar.', 'Vazgeç']
    : ['Fişte FPS', `Kareleri okumak izin ister. ${a.state === 'off' ? 'Windows bir kez yönetici onayı sorar ve hesabını "Performance Log Users" grubuna ekler. Bu grup performans kaydı tutabilir, yönetici olmaz. Kapatınca gruptan çıkarırız. Oyuna kod sokulmaz, ama hile koruması firmalarının bu ölçüme verdiği resmî bir onay da yok.' : 'Bu bilgisayarda izin zaten var.'}`, 'FPS\'i aç'];
  AL.fpsSwitch = async (b, a) => { b.disabled = true; try { const n = await AL.invoke('session_fps', { on: !a.wanted }); return n; } catch (e) { AL.toast(String(e)); return null; } finally { b.disabled = false; } };

  AL.pages.sessions = async (main, arg) => {
    const [d, prefs] = await Promise.all([AL.invoke('sessions_list'), AL.invoke('get_prefs')]), byId = /^\d+$/.test(arg || '') && d.list.find(s => s.id === +arg);
    const name = g => d.names[g] || (d.list.find(s => s.game === g) || {}).name || 'Oyun', games = [...new Set(d.list.map(s => s.game))];
    let game = !byId && games.includes(arg) ? arg : '', at = byId || d.list.find(s => !game || s.game === game), more = 30;
    AL.alarmDot(d.alarms);
    const [t, note, act] = AL.fpsText(d.access);
    main.innerHTML = `<h1>Seans Fişleri</h1><p class="intro">Oyunu kapatınca fişi çıkar: ne kadar oynadın, ne kadar takıldı, arkada kim ne yedi. FPS normalden düşükse Düşüş Alarmı burada haber verir.</p>
      <div id="alarms"></div>
      ${prefs.receipts === 'off' ? '<div class="card notice"><div><h2>Fişler kapalı</h2><p>Yeni seans kaydedilmiyor.</p></div><a class="btn btn--sm" href="#settings/receipts">Ayarları aç</a></div>' : ''}
      ${prefs.receipts !== 'off' && !(d.access.wanted && d.access.state === 'ready') ? `<div class="card notice" id="fps"><div><h2>${t}</h2><p>${note}</p></div>${d.access.wanted ? '' : `<button type="button" class="btn btn--primary btn--sm" id="fpsOn">${act}</button>`}</div>` : ''}
      ${d.list.length ? `<div class="till"><div class="past">${games.length > 1 ? `<div class="field"><label class="label" for="sg">Oyun</label><select id="sg"><option value="">Hepsi</option>${games.map(g => `<option value="${esc(g)}"${g === game ? ' selected' : ''}>${esc(name(g))}</option>`).join('')}</select></div>` : ''}<div id="trend"></div><ul class="rows slips" id="list"></ul></div><div class="roll"><div id="slip"></div><div class="bar"><button type="button" class="btn btn--primary btn--sm" id="save">PNG kaydet</button><button type="button" class="btn btn--sm" id="copy">Kopyala</button><button type="button" class="btn btn--sm" id="del">Sil</button></div></div></div>`
        : `<div class="card empty">Henüz fiş yok. Bir oyunu en az 3 dakika oyna ve kapat, fişi burada olur.${prefs.closeToTray ? '' : ' Bunun için Ties Tweaker\'ın açık kalması gerekir. <a href="#settings/general">Pencereyi kapatınca da çalışsın</a>'}</div>`}`;
    const reload = () => AL.route();
    $('#alarms', main).innerHTML = d.alarms.map(a => AL.alarmHTML(a, name(a.game))).join(''); AL.wireAlarms(main, reload);
    const on = $('#fpsOn', main); if (on) on.addEventListener('click', async () => { if (await AL.fpsSwitch(on, d.access)) reload(); });
    if (!d.list.length) return;
    const model = () => AL.slip(at, d.list, d.alarms.find(a => !a.measured && a.id === at.id));
    function draw(print) {
      const list = d.list.filter(s => !game || s.game === game);
      if (!list.includes(at)) at = list[0];
      $('#list', main).innerHTML = list.slice(0, more).map(s => `<li${s === at ? ' class="on"' : ''}><button type="button" data-slip="${s.id}" aria-pressed="${s === at}"><span><b>${esc(s.name)}</b><small>${when(s.at)}</small></span><span>${AL.long(s.seconds)}<small>${s.fps ? num(s.fps.avg) + ' FPS' : '&nbsp;'}</small></span></button></li>`).join('') + (list.length > more ? '<li><button type="button" class="more" id="more">Daha eskiler</button></li>' : '');
      const tr = d.list.filter(s => s.game === at.game && s.fps).slice(0, 24).reverse(), top = Math.max(1, ...tr.map(s => s.fps.usual));
      $('#trend', main).innerHTML = tr.length > 1 ? `<figure class="trend"><div>${tr.map(s => `<button type="button" data-slip="${s.id}" aria-pressed="${s === at}" style="--h:${(100 * s.fps.usual / top).toFixed(1)}%" title="${when(s.at)}: ${num(s.fps.usual)} FPS" aria-label="${when(s.at)}: ${num(s.fps.usual)} FPS"></button>`).join('')}</div><figcaption>${esc(name(at.game))}, seans seans genelde alınan FPS. En çok ${num(top)}.</figcaption></figure>` : '';
      const box = $('#slip', main); box.innerHTML = AL.slipHTML(model()); box.className = print ? 'printing' : ''; if (print) { box.offsetWidth; }
      $$('[data-slip]', main).forEach(b => b.addEventListener('click', () => { const id = +b.dataset.slip, where = b.closest('.trend') ? '.trend' : '#list'; at = d.list.find(s => s.id === id); draw(true); const n = $(`${where} [data-slip="${id}"]`, main); if (n) n.focus({ preventScroll: true }); }));
      const m = $('#more', main); if (m) m.addEventListener('click', () => { more += 30; draw(); });
    }
    if ($('#sg', main)) $('#sg', main).addEventListener('change', e => { game = e.target.value; more = 30; draw(true); });
    const work = (id, fn) => $(id, main).addEventListener('click', async e => { const b = e.currentTarget; b.disabled = true; try { await fn(b); } catch (x) { AL.toast(String(x && x.message || x)); } b.disabled = false; });
    work('#save', async () => { const f = await AL.slipSave(model(), true); AL.toast(`Kaydedildi: ${f}`); });
    work('#copy', async () => { const blob = await AL.slipPNG(model()); await navigator.clipboard.write([new ClipboardItem({ 'image/png': blob })]); AL.toast('Fiş kopyalandı, istediğin sohbete yapıştır.'); });
    work('#del', async () => { if (!await AL.ask('Bu fiş silinsin mi?', 'Düşüş Alarmı da artık bu seansı hesaba katmaz. Geri alınamaz.', 'Sil')) return; await AL.invoke('session_delete', { id: at.id }); location.hash === '#sessions' ? reload() : location.hash = '#sessions'; });
    main.addEventListener('look', () => draw());
    draw(true);
  };
  AL.on('receipt', r => { if (/^#sessions/.test(location.hash)) AL.route(); if (r.alarm) AL.toast(`${r.name} normalden yavaş çalıştı. Ayrıntısı Seans Fişleri'nde.`); AL.alarmDot(); });
  AL.on('goto', h => { if (location.hash === '#' + h) AL.route(); else location.hash = '#' + h; });
  AL.alarmDot();
})();
