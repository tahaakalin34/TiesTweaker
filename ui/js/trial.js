/* Önce test et: opening a risky setting starts with an offer to measure whether it is worth it. The test survives a restart. */
(function () {
  const { $, $$, esc } = AL;
  const TALK = {
    better: ['İşe yaradı', 'ok', 'Bu bilgisayarda gerçekten kazandırdı. Bedeli sana uyuyorsa açık kalsın.', true],
    same: ['Fark yok', 'warn', 'Ölçülebilir bir kazanç çıkmadı. Bedelini boşuna ödeme, kapalı kalsın.', false],
    worse: ['Kötüleşti', 'bad', 'Bu bilgisayarda zarar verdi. Kapalı kalsın.', false],
    mixed: ['Karışık sonuç', 'warn', 'Bir yandan kazandırıp bir yandan kaybettirdi. Kapalı kalması daha güvenli.', false]
  };
  const pct = x => `${Math.abs(x) < .05 ? '' : x > 0 ? '+' : '−'}%${AL.num(Math.abs(x), 1)}`;
  const sum = r => `Ortalama FPS ${pct(r.avg)}, en kötü %1 ${pct(r.low)}`;
  const live = t => t.id.startsWith('cores@');
  let busy = null; // the measurement that runs, also while another page is open

  /** One line about a finished test, for the setting's own card. */
  AL.trialNote = t => t && t.result ? `Testin (${t.name}): ${TALK[t.result.outcome][0].toLocaleLowerCase('tr')}. ${sum(t.result)}.` : '';

  /** Someone wants to open a risky setting. True = open it now. `game` is fixed for settings that belong to one. */
  AL.risky = async (s, game) => {
    if (!AL.general().askRisky) return true;
    const last = (await AL.invoke('trials')).find(t => t.id === s.id), price = `<p><b>Bedeli:</b> ${esc(s.cost)}</p>`;
    if (last && last.stage !== 'done') { await AL.choose(s.title, '<p>Bu ayarın testi yarıda. Önce onu bitir ya da testten vazgeç.</p>', [['ok', 'Teste git', true]]); show(s.id); return false; }
    let pick;
    if (last) {
      const [, , advice, good] = TALK[last.result.outcome];
      pick = await AL.choose('Emin misin?', `<p>${esc(s.title)}</p><p>${esc(AL.trialNote(last))} ${advice}</p>${price}`, [['', 'Vazgeç', !good], ['test', 'Yeniden test et'], ['yes', 'Eminim, aç', good]]);
      if (pick.v === 'yes') return true;
    } else {
      pick = await AL.choose('Önce test edelim mi?', `<p><b>${esc(s.title)}</b> riskli rafta. Oyununda önce kapalıyken, sonra açıkken ölçerim. Açmaya değip değmediğini rakam söyler.</p>${price}`, [['', 'Vazgeç'], ['skip', 'Testsiz aç'], ['test', 'Önce test et', true]]);
      if (pick.v === 'skip') return AL.ask('Emin misin?', `${s.title} test edilmeden açılacak. ${s.cost}`, 'Eminim, aç');
    }
    if (pick.v === 'test') await setup(s, game);
    return false;
  };

  async function setup(s, game) {
    if (!game) {
      const list = (await AL.invoke('list_games')).filter(g => !g.hidden).sort((a, b) => b.running - a.running || (AL.store.get('played', {})[b.id] || 0) - (AL.store.get('played', {})[a.id] || 0));
      if (!list.length) return AL.toast('Test için bir oyun lazım. Oyunlar sayfasından ekle.');
      const r = await AL.choose('Hangi oyunda test edelim?', `<p>Yapay zekâya karşı maç, antrenman alanı ya da hep aynı geçen bir sahne en doğru sonucu verir.</p><select name="game" aria-label="Test oyunu">${list.map(g => `<option value="${esc(g.id)}">${esc(g.name)}${g.running ? ' (açık)' : ''}</option>`).join('')}</select>`, [['', 'Vazgeç'], ['go', 'Devam', true]]);
      if (r.v !== 'go') return; game = r.f.game;
    }
    try { await AL.invoke('trial_begin', { id: s.id, game }); } catch (e) { return AL.toast(String(e)); }
    await redraw(); show(s.id);
  }
  const show = id => { const c = $(`[data-trial="${CSS.escape(id)}"]`); if (!c) { location.hash = '#bench'; return; } c.scrollIntoView({ block: 'center', behavior: AL.reduce ? 'auto' : 'smooth' }); const b = $('.btn--primary', c) || $('.btn', c); if (b) b.focus({ preventScroll: true }); };

  const STEPS = [['before', 'İlk ölçüm'], ['apply', 'Ayarı aç'], ['restart', 'Yeniden başlat'], ['after', 'İkinci ölçüm'], ['done', 'Sonuç']];
  function card(t) {
    const steps = live(t) ? [['before', 'Ölçüm'], ['done', 'Sonuç']] : STEPS.filter(s => s[0] !== 'restart' || t.restart), at = steps.findIndex(s => s[0] === t.stage), mine = busy && busy.id === t.id;
    const closed = `<p>Önce <b>${esc(t.name)}</b> oyununu aç, ölçeceğin yere gel, sonra buraya dön.</p>`, m = AL.measure();
    const b = (act, label, main, off) => `<button type="button" class="btn${main ? ' btn--primary' : ''}" data-act="${act}"${off || (busy && act !== 'x') ? ' disabled' : ''}>${label}</button>`, start = !t.running ? b('play', 'Oyunu başlat', true) : '', quit = mine ? '' : b('drop', 'Testten vazgeç');
    let text, act;
    if (mine) { text = `<p>Ölçüm sürüyor. İzin penceresi çıktıysa onayla, oyuna dön ve aynı yerde oynamaya devam et. Yaklaşık ${live(t) ? `${2 + Math.round(m.delay / 60)} dakika` : `${90 + m.delay} saniye`} sürer, bitince ses gelir.</p>${AL.bar(100)}`; act = ''; }
    else if (t.stage === 'before') { text = `${t.running ? '' : closed}<p>${live(t) ? 'Oyun açıkken çekirdek seçimini iki kez açıp kapatır, dört parçayı birbiriyle karşılaştırırım. Yeniden başlatmak gerekmez.' : '90 saniye boyunca aynı sahnede oyna. Aynı yeri sonra bir daha ölçeceğiz.'}</p>`; act = start + b('measure', live(t) ? 'Testi başlat' : 'İlk ölçümü al', t.running, !t.running) + quit; }
    else if (t.stage === 'apply') { text = `<p>Ayar kapalıyken: ${marks(t.before)}. Şimdi ayarı açıyorum${t.restart ? ', sonra bilgisayarını yeniden başlatman gerekecek' : ''}.</p>`; act = b('apply', 'Ayarı aç', true) + quit; }
    else if (t.stage === 'restart') { text = '<p>Ayar açıldı ama Windows onu yeniden başlatınca kullanır. <b>Başlat > Güç > Yeniden başlat</b> de. "Kapat" yetmez, Windows eski hâlini saklar. Dönünce test buradan devam eder.</p>'; act = quit; }
    else if (t.stage === 'after') { text = `${t.running ? '' : closed}<p>Ayar devrede. İlk ölçümdeki sahnenin aynısını oyna. O zaman ${marks(t.before)} çıkmıştı.</p>`; act = start + b('measure', 'İkinci ölçümü al', t.running, !t.running) + quit; }
    else { const r = t.result, good = TALK[r.outcome][3];
      text = `<dl class="nums"><div><dt>Ortalama FPS</dt><dd>${AL.num(r.before.avg)} <i>→</i> ${AL.num(r.after.avg)}</dd><small>${pct(r.avg)}</small></div><div><dt>En kötü %1</dt><dd>${AL.num(r.before.low)} <i>→</i> ${AL.num(r.after.low)}</dd><small>${pct(r.low)}</small></div></dl><p><b>${TALK[r.outcome][2]}</b> ${r.noise > 8 ? `Sahne çok değişkendi, %${AL.num(r.noise)} altındaki farkı şans saydım. Daha sakin bir yerde yeniden denemek iyi olur.` : `%${AL.num(r.noise, 1)} altındaki farkı şans saydım.`}</p>`;
      act = good ? b('keep', live(t) ? 'Aç' : 'Açık kalsın', true) + b('off', live(t) ? 'Kapalı kalsın' : 'Geri al') : b('off', live(t) ? 'Kapalı kalsın' : 'Geri al', true) + b('keep', live(t) ? 'Yine de aç' : 'Yine de açık kalsın');
      act += b('again', 'Yeniden test et'); }
    return `<article class="card trial" data-trial="${esc(t.id)}">${t.stage === 'done' ? `<span class="stamp stamp--${TALK[t.result.outcome][1]}">${TALK[t.result.outcome][0]}</span>` : ''}<h3>${esc(t.title)}</h3><p class="muted">${esc(t.name)}</p>
      <ol class="stages">${steps.map(([, n], i) => `<li${i < at || t.stage === 'done' ? ' class="past"' : i === at ? ' aria-current="step"' : ''}>${n}</li>`).join('')}</ol>${text}<div class="bar">${act}</div><p class="msg" role="status"></p></article>`;
  }
  const marks = m => { const mean = k => m.reduce((s, x) => s + x[k], 0) / m.length; return `ortalama <b>${AL.num(mean('avg'))} FPS</b>, en kötü %1 <b>${AL.num(mean('low'))}</b>`; };

  let boxes = [];
  const redraw = () => Promise.all(boxes.filter(b => b.el.isConnected || !b.seen).map(draw));
  const dot = all => { const n = all.some(t => t.stage === 'after' || (t.stage === 'done' && t.kept == null)), a = $('#nav a[href="#bench"]'); a.classList.toggle('has-alarm', n); a.title = n ? 'Tweak Tezgâhı, süren test var' : 'Tweak Tezgâhı'; };
  async function draw(b) {
    const all = await AL.invoke('trials'); dot(all); const list = all.filter(t => b.want(t) && (t.stage !== 'done' || t.kept == null));
    b.seen = b.seen || b.el.isConnected;
    b.el.innerHTML = list.length ? `<section class="rack"><h2>${b.title}</h2><p>Sonucu görüp kararı sen verirsin.</p><div class="trials">${list.map(card).join('')}</div></section>` : '';
    $$('[data-act]', b.el).forEach(x => x.addEventListener('click', () => { const t = list.find(t => t.id === x.closest('.trial').dataset.trial); act(t, x.dataset.act, x); }));
    if (b.after) b.after(all);
  }
  /** Shows the tests `want` picks in `el` and keeps them current. */
  AL.trials = (el, title, want, after) => { boxes = boxes.filter(b => b.el.isConnected); const b = { el, title, want, after }; boxes.push(b); return draw(b); };

  const DO = {
    play: t => AL.invoke('start_game', { id: t.game }).then(() => AL.toast('Oyun açılıyor')),
    apply: t => AL.invoke('trial_apply', { id: t.id }),
    async drop(t) { if ((t.stage === 'before' && !t.before.length) || await AL.ask('Testten vazgeç', t.on ? 'Ölçümler silinir ve ayar eski hâline döner.' : 'Şimdiye kadarki ölçümler silinir.', 'Vazgeç ve sil')) await AL.invoke('trial_drop', { id: t.id }); },
    async keep(t) { if (await AL.ask('Emin misin?', `${t.title}: ${sum(t.result)}. ${TALK[t.result.outcome][2]}`, live(t) ? 'Eminim, aç' : 'Eminim, açık kalsın')) { await AL.invoke('trial_decide', { id: t.id, keep: true }); AL.toast('Ayar devrede. Tamirci Günlüğü\'nden ya da buradan kapatabilirsin.'); } },
    async off(t) { await AL.invoke('trial_decide', { id: t.id, keep: false }); AL.toast(t.restart ? 'Ayar kapatıldı. Yeniden başlatınca tamamen eski hâline döner.' : 'Kapalı kaldı.'); },
    async again(t) { if (!live(t)) await AL.invoke('trial_decide', { id: t.id, keep: false }); await AL.invoke('trial_begin', { id: t.id, game: t.game }); if (t.restart) AL.toast('Ayar kapatıldı. Doğru sonuç için ilk ölçümden önce de bilgisayarı yeniden başlat.'); },
    async measure(t) { busy = { id: t.id }; const run = AL.invoke('trial_measure', { id: t.id, delay: AL.measure().delay }); redraw(); try { await run; AL.sound('ok', true); } finally { busy = null; } }
  };
  async function act(t, what, button) {
    const say = (id, text) => { const c = $(`[data-trial="${CSS.escape(id)}"] .msg`); if (c) { c.textContent = text; c.classList.add('msg--bad'); } else AL.toast(text); };
    button.disabled = true;
    let error = ''; try { await DO[what](t); } catch (e) { error = String(e); }
    await redraw(); if (error) say(t.id, error); else if (what !== 'play') { const c = $(`[data-trial="${CSS.escape(t.id)}"] .btn--primary`); if (c) c.focus({ preventScroll: true }); }
  }
  // A game opened or closed: the buttons depend on it.
  AL.on('live', () => { if (boxes.some(b => b.el.isConnected)) redraw(); });
  /** Reminds of a test that waited for the restart. */
  AL.trialReminder = async () => { const all = await AL.invoke('trials').catch(() => []); dot(all); const t = all.find(t => t.stage === 'after'); if (t) AL.toast(`${t.title}: testin ikinci ölçümü kaldı. ${t.name} oyununu aç, sonra Tweak Tezgâhı'na gel.`); };
})();
