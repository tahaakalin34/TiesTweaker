/* Sign-ins for the built-in browser: asks first, then which browser. Firefox and its relatives let us copy them; Edge, Chrome and the
   like lock theirs, so there the user signs in once, on each site's own page. */
(function () {
  const { $, $$, esc } = AL;
  let open;
  /** `ask`: begin with the question. Gives back true when the user said yes. */
  AL.accounts = (ask = true) => open || (open = new Promise(done => {
    const d = document.createElement('dialog'); d.className = 'ask acc'; d.setAttribute('aria-labelledby', 'accT');
    document.body.append(d);
    let yes = !ask, timer, picked = '';
    const page = (title, html, foot) => { d.innerHTML = `<h2 id="accT" tabindex="-1">${esc(title)}</h2>${html}<div class="bar">${foot}</div>`; $('h2', d).focus({ preventScroll: true }); };
    const b = (act, text, main) => `<button type="button" class="btn${main ? ' btn--primary' : ''}" data-a="${act}">${text}</button>`;

    function question() {
      page('Müzik ve yayınlar girişli açılsın mı?', `<p>Daha iyi bir deneyim için, kullandığın tarayıcıdaki Spotify, YouTube, Kick ve Twitch oturumlarını (çerezlerini) Ties Tweaker'ın kendi tarayıcısına getirebiliriz. Çalma listelerin, aboneliklerin ve takip ettiğin yayıncılar hazır gelir.</p>
        <ul class="vows"><li>Yalnızca müzik ve yayın sitelerine bakarız. YouTube, Google hesabıyla çalıştığı için o da gelir.</li><li>Şifrelerine ve geçmişine dokunmayız, hiçbir şey bilgisayarından çıkmaz.</li><li>İstediğin an Ayarlar &gt; Tarayıcı bölümünden silersin.</li></ul>`, b('no', 'Hayır') + b('yes', 'İzin ver', true));
    }
    async function which() {
      const a = await AL.invoke('accounts');
      if (!a.browsers.length) return list(a, '');
      page('Hangi tarayıcıdan?', `<div class="brs">${a.browsers.map(x => `<button type="button" data-b="${esc(x.name)}">${AL.face(x.name)}<span><b>${esc(x.name)}</b><small>${x.copy ? 'Oturumların kopyalanır' : 'Her siteye bir kez giriş yaparsın'}</small></span></button>`).join('')}</div>${a.browsers.some(x => !x.copy) ? '<p class="fine">Edge ve Chrome gibi tarayıcılar oturumlarını şifreleyip kendilerine kilitler. O kilidi kırmaya çalışmayız.</p>' : ''}`, b('no', 'Vazgeç'));
    }
    async function take(name) {
      picked = name; $$('button', d).forEach(x => { x.disabled = true; }); const x = $(`[data-b="${CSS.escape(name)}"]`, d); x.setAttribute('aria-busy', 'true');
      const copy = /kopyalanır/.test(x.textContent);
      try { const a = await AL.invoke('accounts_from', { browser: name }); list(a, copy ? 'copy' : 'login'); }
      catch (e) { await which(); $('.bar', d).insertAdjacentHTML('beforebegin', `<p class="msg msg--bad" role="alert">${esc(e)}</p>`); }
    }
    const rows = a => a.services.map(s => `<li>${AL.logo(s.name)}<b>${esc(s.name)}</b>${s.signed ? '<span class="in">Giriş yapıldı</span>' : `<button type="button" class="btn btn--sm" data-login="${esc(s.name)}">Giriş yap</button>`}</li>`).join('');
    function list(a, how) {
      const n = a.services.filter(s => s.signed).length;
      page('Hesapların', `<p>${how === 'copy' ? (n ? `${esc(picked)} tarayıcısından ${n} oturum geldi. Eksik olana bir kez giriş yapman yeterli.` : `${esc(picked)} tarayıcısında bu sitelerde açık bir oturum yok. Bir kez giriş yaparsan hep açık kalır.`) : `Sitenin kendi sayfası açılır, şifreni biz görmeyiz. Bir kez giriş yaptığın hesap burada açık kalır.`}</p><ul class="accs">${rows(a)}</ul>`, b('done', 'Bitti', true));
      let all = a, last = rows(a);
      clearInterval(timer); timer = setInterval(async () => { all = await AL.invoke('accounts').catch(() => all); const now = rows(all), ul = $('.accs', d); if (ul && now !== last) { ul.innerHTML = last = now; } }, 2000);
      d.logins = name => all.services.find(s => s.name === name);
    }
    d.addEventListener('click', async e => {
      const x = e.target.closest('button'); if (!x || x.disabled) return;
      if (x.dataset.a === 'yes') { yes = true; which(); }
      else if (x.dataset.a) d.close();
      else if (x.dataset.b) take(x.dataset.b);
      else if (x.dataset.login) { x.setAttribute('aria-busy', 'true'); try { await AL.invoke('web_open', { url: d.logins(x.dataset.login).login, big: false }); } catch (y) { AL.toast(String(y)); } x.removeAttribute('aria-busy'); }
    });
    d.addEventListener('close', () => { clearInterval(timer); d.remove(); open = null; done(yes); });
    d.showModal(); if (ask) question(); else which();
  }));
})();
