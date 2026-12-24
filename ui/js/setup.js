/* Otomatik kurulum: three questions, then a list of exactly what would change. Nothing happens before "Uygula", nothing risky is ever on
   the list, and every step lands in Tamirci Günlüğü like any other change. */
(function () {
  const { $, $$, esc } = AL;
  const ASK = [
    ['goal', T('Senin için en önemlisi ne?'), [['fps', T('En yüksek FPS'), T('Isı ve fan sesi önemli değil.')], ['mid', T('Denge'), T('Hızlı olsun ama abartmasın.')], ['cool', T('Sessiz ve serin'), T('Fan az dönsün, laptop yanmasın.')]]],
    ['kind', T('Ne tür oyunlar oynuyorsun?'), [['fast', T('Rekabetçi'), T('CS2, Valorant, Rocket League gibi.')], ['story', T('Hikâyeli'), T('Görüntü ve rahatlık önde.')], ['both', T('İkisi de'), '']]],
    ['extra', T('Oyun sırasında neler olsun?'), [['clips', T('Klip kaydı'), T('Kısayolla son 30 saniye.')], ['receipts', T('Seans Fişi'), T('Oyun kapanınca özet.')], ['alarm', T('Düşüş Alarmı'), T('Oyun yavaşlarsa haber.')], ['heat', T('Sıcaklık uyarısı'), T('Kart çok ısınınca haber.')], ['hud', T('Köşe göstergesi'), T('Ping, RAM ve şarkı.')]], true]
  ];
  /** What the answers ask for: tweak id -> on. Red shelf settings are filtered out again below, whatever stands here. */
  function wish(a, hw) {
    const w = { game_mode: true, bg_recording: true, game_capture: true, ads: true, delivery_opt: true };
    if (a.goal !== 'cool') Object.assign(w, { power_fine: true, windowed: true });
    if (a.goal === 'fps') w.power_plan = true;
    if (a.kind !== 'story') Object.assign(w, { mouse_accel: true, sticky_keys: true, windowed: true });
    for (const t of hw ? hw.tips : []) if (t.tweak && !(a.goal === 'cool' && ['power_plan', 'power_fine'].includes(t.tweak))) w[t.tweak] = t.want; // the exact model knows best
    return w;
  }
  AL.setupPlan = (a, list, hw, dials) => {
    const w = wish(a, hw), out = list.filter(t => t.id in w && t.on != null && t.on !== w[t.id] && String(t.shelf).toLowerCase() !== 'red').map(t => ({ id: t.id, title: t.title, what: t.what, cost: t.cost, admin: t.admin, restart: t.restart, run: () => AL.invoke('set_tweak', { id: t.id, on: w[t.id] }) }));
    const c = dials && dials.cool;
    if (a.goal === 'cool' && dials && dials.laptop && c && !c.value) { const v = c.choices.map(x => x[0]).sort((x, y) => Math.abs(x - 3500) - Math.abs(y - 3500))[0]; if (v) out.push({ id: 'cool', title: T`Serin mod, ${AL.num(v / 1000, 1)} GHz`, what: c.what, cost: c.cost, run: () => AL.invoke('set_dial', { id: 'cool', value: v }) }); }
    return out;
  };
  const prefsOf = (x, p) => { const o = {}; if (x.clips !== p.clips) o.clips = x.clips; if (x.receipts !== (p.receipts !== 'off')) o.receipts = x.receipts ? 'show' : 'off'; if (x.alarm !== p.alarm) o.alarm = x.alarm; if (x.alarm && !x.receipts) o.receipts = 'quiet'; if (x.heat !== p.heat) o.heat = x.heat; if (x.hud !== p.hud) o.hud = x.hud; return o; };

  let open;
  /** Answers true once something was applied or the user said the PC is fine as it is. */
  AL.setup = () => open || (open = new Promise(done => {
    const d = document.createElement('dialog'), a = { goal: 'mid', kind: 'both' }; let i = 0, finished = false, p;
    d.className = 'ask setup'; d.setAttribute('aria-labelledby', 'setT'); document.body.append(d);
    const page = (title, html, foot) => { d.innerHTML = `<p class="muted">${i < ASK.length ? T`Soru ${i + 1} / ${ASK.length}` : ''}</p><h2 id="setT" tabindex="-1">${esc(title)}</h2>${html}<div class="bar">${foot}</div>`; $('#setT', d).focus(); };
    const B = (k, n, main, off) => `<button type="button" class="btn${main ? ' btn--primary' : ''}" data-s="${k}"${off ? ' disabled' : ''}>${n}</button>`;
    function ask() {
      const [k, title, opts, many] = ASK[i];
      page(title, `<div class="choices" role="group" aria-labelledby="setT">${opts.map(([v, n, s]) => `<label class="choice"><input type="${many ? 'checkbox' : 'radio'}" name="${k}" value="${v}"${(many ? a.extra[v] : a[k] === v) ? ' checked' : ''}><span><b>${n}</b>${s ? `<small>${s}</small>` : ''}</span></label>`).join('')}</div>`, `${i ? B('back', T('Geri')) : B('close', T('Vazgeç'))}${B('next', T('Devam'), true)}`);
      $$('input', d).forEach(x => x.addEventListener('change', () => { if (many) a.extra[x.value] = x.checked; else a[k] = x.value; }));
    }
    let plan = [], extra = {};
    async function review() {
      page(T('Bakıyorum'), `<p class="muted">${T`Bilgisayarının şu anki ayarları okunuyor.`}</p>`, '');
      const [list, hw, dials] = await Promise.all([AL.invoke('list_tweaks'), AL.invoke('hardware').catch(() => null), AL.invoke('dials').catch(() => null)]);
      plan = AL.setupPlan(a, list, hw, dials); extra = prefsOf(a.extra, p);
      const names = { clips: T('Klip kaydı'), receipts: T('Seans Fişi'), alarm: T('Düşüş Alarmı'), heat: T('Sıcaklık uyarısı'), hud: T('Köşe göstergesi') }, on = Object.entries(extra).map(([k, v]) => `${names[k]} ${v === false || v === 'off' ? T('kapanır') : T('açılır')}`);
      if (!plan.length && !on.length) { finished = true; return page(T('Değiştirecek bir şey yok'), `<p>${T`Cevaplarına göre bilgisayarın zaten doğru ayarda.`}</p>`, B('close', T('Tamam'), true)); }
      page(T('Şunlar değişecek'), `<ul class="plan">${plan.map((t, n) => `<li><label><input type="checkbox" checked data-n="${n}"><span><b>${esc(t.title)}</b><small>${esc(t.what)}</small><small>${T`Bedeli: ${esc(t.cost)}`}</small>${t.admin || t.restart ? `<small class="tags">${t.admin ? `<span class="badge">${T`Yönetici izni sorar`}</span>` : ''}${t.restart ? `<span class="badge">${T`Yeniden başlatınca`}</span>` : ''}</small>` : ''}</span></label></li>`).join('')}${on.map(t => `<li class="own"><b>${esc(t)}</b></li>`).join('')}</ul><p class="muted">${T`İstemediğinin tikini kaldır. Hepsi Tamirci Günlüğü'nden geri alınır. Riskli ayarlar bu listeye hiç girmez.`}</p>`, `${B('back', T('Geri'))}${B('apply', T('Uygula'), true)}`);
    }
    async function apply() {
      const go = $$('[data-n]', d).filter(x => x.checked).map(x => plan[+x.dataset.n]), bad = [];
      page(T('Uygulanıyor'), `<p id="setNow" role="status"></p>${AL.bar(0)}`, '');
      for (const [n, t] of go.entries()) { $('#setNow', d).textContent = t.title; $('.meter', d).style.setProperty('--p', `${100 * n / go.length}%`); try { await t.run(); } catch (e) { bad.push(`${t.title}: ${e}`); } }
      try { if (Object.keys(extra).length) { await AL.setPrefs(extra); await AL.invoke('hotkeys', { reload: true }); } const n = await AL.invoke('get_prefs'); await AL.setPrefs({ asked: [...new Set([...n.asked, 'setup', 'clips', 'receipts', 'alarm'])] }); } catch (e) { bad.push(String(e)); }
      finished = true; const again = go.some(t => t.restart && !bad.some(b => b.startsWith(t.title)));
      page(bad.length ? T('Çoğu hazır') : T('Hazırsın'), `<p>${T`${go.length - Math.min(bad.length, go.length)} ayar uygulandı.`}${again ? ` ${T`Bazıları bilgisayarı yeniden başlatınca geçerli olur.`}` : ''}</p>${bad.length ? `<ul class="plan">${bad.map(b => `<li class="bad">${esc(b)}</li>`).join('')}</ul>` : ''}<p class="muted">${T`İşe yarayıp yaramadığını Kanıt Makinesi'nde ölçebilirsin.`}</p>`, B('close', T('Bitti'), true));
      AL.click('open'); if (/^#?(checkup|bench|clips|sessions|settings|log)?/.test(location.hash)) AL.route();
    }
    d.addEventListener('click', e => {
      const b = e.target.closest('[data-s]'); if (!b) return; const k = b.dataset.s;
      if (k === 'close') d.close(); else if (k === 'back') { i--; ask(); } else if (k === 'apply') apply(); else { i++; if (i < ASK.length) ask(); else review().catch(x => page(T('Okunamadı'), `<p>${esc(x)}</p>`, B('close', T('Kapat'), true))); }
    });
    d.addEventListener('cancel', e => { if (!$('[data-s]', d)) e.preventDefault(); }); // not in the middle of a change
    d.addEventListener('close', () => { d.remove(); open = null; done(finished); });
    AL.invoke('get_prefs').then(x => { p = x; a.extra = { clips: true, receipts: true, alarm: true, heat: p.heat, hud: p.hud }; ask(); d.showModal(); }).catch(e => { AL.toast(String(e)); d.remove(); open = null; done(false); });
  }));
})();
