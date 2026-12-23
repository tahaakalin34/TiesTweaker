/* The first start: a short walk around the app that points at the real buttons. After it, two features that start switched off are
   offered in the corner, one at a time. A "no" is answered with where to find it later, and is never asked again. */
(function () {
  const { $, esc } = AL;
  const STOPS = [
    [null, 'Ties Tweaker\'a hoş geldin', 'Oyun bilgisayarını tek yerden hızlandır, ölç ve yönet. Bir dakikada gezdirelim.'],
    ['#nav a[href="#checkup"]', 'Önce Check-up', 'Bilgisayarına bakar, düzeltmeye değer olanı söyler. Sadece okur. Umursamadığın uyarıyı çarpıyla gizlersin.'],
    ['#nav a[href="#bench"]', 'Ayarlar tezgâhta', 'Her ayarın ne kazandırdığı ve bedeli yanında yazar. Hepsi Tamirci Günlüğü\'nden geri alınır.'],
    ['#nav a[href="#games"]', 'Her oyuna kendi ayarı', 'Oyun açılınca profili devreye girer, kapanınca her şey eski hâline döner. Listede olmayanı adını yazıp eklersin.'],
    ['#nav a[href="#proof"]', 'Sözüne değil, FPS\'e bak', 'Bir ayarın işe yarayıp yaramadığını Kanıt Makinesi önce ve sonra ölçerek gösterir.'],
    ['#tbMusic', 'Müzik ve video yandan gelir', 'PC\'de ne çalıyorsa buradan yönetirsin. YouTube, Twitch ya da Kick\'i oyunun yanında, uygulamanın içinde izleyebilirsin.'],
    ['#tbConsole', 'Koltuktan oynarken', 'Konsol modu tam ekran açılır, gamepad ile gezilir.'],
    ['.looker', 'Görünüm senin', 'Sade Basic ya da retro Arcade. Buradan istediğin an değiştir.']
  ];
  const seen = async what => { const p = await AL.invoke('get_prefs'); if (!p.asked.includes(what)) await AL.setPrefs({ asked: [...p.asked, what] }); };

  let open;
  AL.tour = () => open || (open = new Promise(done => {
    const d = document.createElement('dialog'); d.className = 'tour'; d.setAttribute('aria-labelledby', 'tourT');
    d.innerHTML = '<div class="spot" aria-hidden="true"></div><div class="say"><div class="tour-mark" aria-hidden="true"></div><h2 id="tourT" tabindex="-1"></h2><p></p><div class="tour-foot"><span class="steps" aria-hidden="true"></span><button type="button" class="btn btn--sm" data-t="skip">Geç</button><button type="button" class="btn btn--sm" data-t="back">Geri</button><button type="button" class="btn btn--sm btn--primary" data-t="next"></button></div></div>';
    document.body.append(d);
    let i = 0; const spot = $('.spot', d), say = $('.say', d), stops = STOPS.filter(s => !s[0] || $(s[0]));
    function place() {
      const el = stops[i][0] && $(stops[i][0]); d.classList.toggle('hello', !el);
      if (!el) { say.style.left = say.style.top = ''; return; }
      el.scrollIntoView({ block: 'nearest', inline: 'nearest' });
      const r = el.getBoundingClientRect(), pad = 5, w = say.offsetWidth, h = say.offsetHeight, right = r.right + w + 40 < innerWidth, below = r.bottom + h + 30 < innerHeight;
      Object.assign(spot.style, { left: r.left - pad + 'px', top: r.top - pad + 'px', width: r.width + 2 * pad + 'px', height: r.height + 2 * pad + 'px' });
      const side = r.height < innerHeight / 2 && right && r.left < innerWidth / 3;
      say.style.left = AL.clamp(side ? r.right + 24 : r.left + r.width / 2 - w / 2, 16, Math.max(16, innerWidth - w - 16)) + 'px';
      say.style.top = AL.clamp(side ? r.top - 10 : below ? r.bottom + 20 : r.top - h - 20, 16, Math.max(16, innerHeight - h - 16)) + 'px';
    }
    function show(n) {
      i = n; const [, t, x] = stops[i], last = i === stops.length - 1;
      $('h2', d).textContent = t; $('p', d).textContent = x; $('.tour-mark', d).innerHTML = i ? '' : AL.mark(document.documentElement.dataset.theme);
      $('.steps', d).innerHTML = stops.map((_, k) => `<i${k === i ? ' class="on"' : k < i ? ' class="was"' : ''}></i>`).join('');
      $('[data-t=back]', d).hidden = !i; $('[data-t=skip]', d).hidden = last; $('[data-t=next]', d).textContent = last ? 'Başla' : i ? 'Sonraki' : 'Gezdir';
      place(); say.style.animation = 'none'; say.offsetWidth; say.style.animation = ''; $('[data-t=next]', d).focus({ preventScroll: true });
    }
    const step = by => { show(i + by); AL.click(by > 0 ? 'step' + (1 + (i - 1) % 3) : 'tap'); };
    d.addEventListener('click', e => { const b = e.target.closest('[data-t]'); if (!b) return; if (b.dataset.t === 'skip') { AL.click('off'); d.close(); } else if (b.dataset.t === 'next' && i === stops.length - 1) { AL.click('open'); d.close(); } else step(b.dataset.t === 'next' ? 1 : -1); });
    d.addEventListener('keydown', e => { if (e.key === 'ArrowRight' && i < stops.length - 1) step(1); if (e.key === 'ArrowLeft' && i) step(-1); });
    addEventListener('resize', place);
    d.addEventListener('close', async () => { removeEventListener('resize', place); d.remove(); open = null; await seen('tour').catch(() => {}); done(); });
    d.showModal(); show(0); AL.click('open');
  }));

  const OFFERS = [
    ['setup', 'Senin için ayarlayalım mı?', 'Üç soru sorarız, bilgisayarına uygun ayarların listesini çıkarırız. Onaylamadan hiçbir şey değişmez.', () => false, async () => { await AL.setup(); return {}; }, ''],
    ['receipts', 'Seans kaydını açmak ister misin?', 'Oyunu kapatınca fişi çıkar: ne kadar oynadın, kartın kaç derece oldu, arkada kim RAM yedi. Kayıtlar bilgisayarından çıkmaz.', p => p.receipts !== 'off', () => ({ receipts: 'show' }), 'Seans kaydı açık. Ties Tweaker açıkken oynadığın oyunların fişi köşede çıkacak.'],
    ['alarm', 'Düşüş Alarmı\'nı açmak ister misin?', 'Bir oyunun eskisinden yavaş çalışırsa haber verir ve arada ne değiştiğini gösterir.', p => p.alarm, p => ({ alarm: true, ...(p.receipts === 'off' ? { receipts: 'quiet' } : {}) }), 'Düşüş Alarmı açık. Seansları karşılaştırabilmesi için Seans Fişleri\'nden FPS\'i de aç.'],
    ['clips', 'Klip kaydını açmak ister misin?', 'Oyunda kısayola basınca son 30 saniye kaydolur. Kayıtlar bilgisayarından çıkmaz.', p => p.clips, () => ({ clips: true }), 'Klip kaydı açık. Oyundayken Ctrl + Alt + F9\'a bas.']
  ];
  const wait = ms => new Promise(r => setTimeout(r, ms));
  async function offer(firstDay) {
    for (const [id, title, text, has, on, yes] of OFFERS) {
      const p = await AL.invoke('get_prefs'); if (p.asked.includes(id) || (firstDay && id === 'clips')) continue; // enough questions for a first day
      if (has(p)) { await seen(id); continue; }
      const c = document.createElement('aside'); c.className = 'offer'; c.setAttribute('aria-label', 'Öneri'); c.dataset.offer = id;
      c.innerHTML = `<h2>${esc(title)}</h2><p>${esc(text)}</p><div class="bar"><button type="button" class="btn btn--sm btn--primary" data-o="yes">${id === 'setup' ? 'Başlat' : 'Aç'}</button><button type="button" class="btn btn--sm" data-o="no">Hayır</button></div>`;
      document.body.append(c);
      // Switched on in Settings meanwhile: the card has nothing left to ask.
      let settle; const answer = new Promise(r => { settle = r; });
      c.addEventListener('click', e => { const b = e.target.closest('[data-o]'); if (b) settle(b.dataset.o); });
      const poll = setInterval(async () => { const n = await AL.invoke('get_prefs').catch(() => null); if (n && has(n)) settle('done'); }, 3000);
      const said = await answer; clearInterval(poll);
      try { if (said === 'yes') { if (id === 'setup') c.hidden = true; const o = await on(await AL.invoke('get_prefs')); if (Object.keys(o).length) await AL.setPrefs(o); if (o.clips) await AL.invoke('hotkeys', { reload: true }); } await seen(id); } catch (e) { AL.toast(String(e)); }
      if (said === 'yes' && !yes) { c.remove(); continue; }
      if (said !== 'done') {
        c.innerHTML = `<p role="status">${said === 'yes' ? esc(yes) : (id === 'setup' ? 'Tamam. ' : 'Tamam, kapalı kalsın. ') + 'Fikrin değişirse ' + ({ setup: '<a href="#settings/general">Ayarlar &gt; Genel</a>', clips: '<a href="#settings/clips">Ayarlar &gt; Klip</a>' }[id] || '<a href="#settings/receipts">Ayarlar &gt; Fiş ve alarm</a>') + ' bölümünden açarsın.'}</p>`;
        if (/^#(sessions|settings)/.test(location.hash)) AL.route();
        await wait(7000);
      }
      c.classList.add('gone'); await wait(AL.reduce ? 0 : 320); c.remove();
    }
  }
  /** Once, after the tour: may the built-in browser start with the sign-ins of the one they already use? */
  async function signIns() {
    if ((await AL.invoke('get_prefs')).asked.includes('browser')) return;
    const yes = await AL.accounts(); await seen('browser');
    if (!yes) AL.toast('Tamam, hiçbir şeye dokunmadık. Fikrin değişirse Ayarlar > Tarayıcı bölümünden getirirsin.');
    await wait(600);
  }
  AL.welcome = async () => { try { const p = await AL.invoke('get_prefs'), firstDay = !p.asked.includes('tour'); if (firstDay) { await wait(500); await AL.tour(); } await wait(900); await signIns(); await offer(firstDay); } catch (e) { console.error(e); } };
})();
