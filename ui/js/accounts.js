/* Sign-ins for the built-in browser: asks first, then which browser. Firefox and its relatives let us copy them; Edge, Chrome and the
   like lock theirs, so there the sites are shown by that browser itself, with the account that is signed in there. */
(function () {
  const { $, $$, esc } = AL;
  let open;
  /** `ask`: begin with the question. Gives back true when the user said yes. */
  AL.accounts = (ask = true) => open || (open = new Promise(done => {
    const d = document.createElement('dialog'); d.className = 'ask acc'; d.setAttribute('aria-labelledby', 'accT');
    document.body.append(d);
    let yes = !ask, timer;
    const page = (title, html, foot) => { d.innerHTML = `<h2 id="accT" tabindex="-1">${esc(title)}</h2>${html}<div class="bar">${foot}</div>`; $('h2', d).focus({ preventScroll: true }); };
    const b = (act, text, main) => `<button type="button" class="btn${main ? ' btn--primary' : ''}" data-a="${act}">${text}</button>`;

    function question() {
      page(T('Müzik ve yayınlar girişli açılsın mı?'), `<p>${T`Daha iyi bir deneyim için, kullandığın tarayıcıdaki Spotify, YouTube, Kick ve Twitch oturumlarını (çerezlerini) Ties Tweaker'ın kendi tarayıcısına getirebiliriz. Çalma listelerin, aboneliklerin ve takip ettiğin yayıncılar hazır gelir.`}</p>
        <ul class="vows"><li>${T`Yalnızca müzik ve yayın sitelerine bakarız. YouTube, Google hesabıyla çalıştığı için o da gelir.`}</li><li>${T`Şifrelerine ve geçmişine dokunmayız, hiçbir şey bilgisayarından çıkmaz.`}</li><li>${T`İstediğin an Ayarlar &gt; Tarayıcı bölümünden silersin.`}</li></ul>`, b('no', T('Hayır')) + b('yes', T('İzin ver'), true));
    }
    async function which() {
      const a = await AL.invoke('accounts');
      if (!a.browsers.length) return list(a, '');
      page(T('Hangi tarayıcıdan?'), `<div class="brs">${a.browsers.map(x => `<button type="button" data-b="${esc(x.name)}"${x.copy ? ' data-copy' : ''}>${AL.face(x.name)}<span><b>${esc(x.name)}</b><small>${x.copy ? T('Oturumların kopyalanır') : T('Oradaki açık hesabın kullanılır')}</small></span></button>`).join('')}</div>${a.browsers.some(x => !x.copy) ? `<p class="fine">${T`Edge ve Chrome gibi tarayıcılar oturumlarını kendilerine kilitler. O kilidi kırmayız: siteleri o tarayıcının kendisi, açık hesabınla gösterir.`}</p>` : ''}`, b('no', T('Vazgeç')));
    }
    async function take(name) {
      $$('button', d).forEach(x => { x.disabled = true; }); const x = $(`[data-b="${CSS.escape(name)}"]`, d); x.setAttribute('aria-busy', 'true');
      const copy = 'copy' in x.dataset;
      try { const a = await AL.invoke('accounts_from', { browser: name }); list(a, copy ? 'copy' : 'link'); }
      catch (e) { await which(); $('.bar', d).insertAdjacentHTML('beforebegin', `<p class="msg msg--bad" role="alert">${esc(e)}</p>`); }
    }
    const rows = a => a.services.map(s => `<li>${AL.logo(s.name)}<b>${esc(s.name)}</b>${s.signed ? `<span class="in">${T`Giriş yapıldı`}</span>` : `${s.via ? `<span class="in">${T`${esc(s.via.replace('Microsoft ', ''))} hesabınla açılır`}</span>` : ''}<button type="button" class="btn btn--sm" data-login="${esc(s.name)}">${s.via ? T`Burada giriş yap` : T`Giriş yap`}</button>`}</li>`).join('');
    function list(a, how) {
      const n = a.services.filter(s => s.signed).length;
      const picked = a.from, link = a.services.some(s => s.via);
      page(T('Hesapların'), `<p>${how === 'link' && link ? T`Bu siteler artık ${esc(picked)} ile, orada açık olan hesabınla açılır. Yeniden şifre istemez. O pencerede tema renkleri ve reklam engelleyicimiz çalışmaz.` : how === 'copy' ? (n ? T`${esc(picked)} tarayıcısından ${n} oturum geldi. Eksik olana bir kez giriş yapman yeterli.` : T`${esc(picked)} tarayıcısında bu sitelerde açık bir oturum yok. Bir kez giriş yaparsan hep açık kalır.`) : T`Sitenin kendi sayfası açılır, şifreni biz görmeyiz. Bir kez giriş yaptığın hesap burada açık kalır.`}</p><ul class="accs">${rows(a)}</ul>`, (link ? b('unlink', T('Bağlantıyı kes')) : '') + b('done', T('Bitti'), true));
      let all = a, last = rows(a);
      clearInterval(timer); timer = setInterval(async () => { all = await AL.invoke('accounts').catch(() => all); const now = rows(all), ul = $('.accs', d); if (ul && now !== last) { ul.innerHTML = last = now; } }, 2000);
      d.logins = name => all.services.find(s => s.name === name);
    }
    d.addEventListener('click', async e => {
      const x = e.target.closest('button'); if (!x || x.disabled) return;
      if (x.dataset.a === 'yes') { yes = true; which(); }
      else if (x.dataset.a === 'unlink') { try { list(await AL.invoke('accounts_from', { browser: '' }), ''); } catch (y) { AL.toast(String(y)); } }
      else if (x.dataset.a) d.close();
      else if (x.dataset.b) take(x.dataset.b);
      else if (x.dataset.login) { x.setAttribute('aria-busy', 'true'); try { await AL.invoke('web_open', { url: d.logins(x.dataset.login).login, big: false, own: true }); } catch (y) { AL.toast(String(y)); } x.removeAttribute('aria-busy'); }
    });
    d.addEventListener('close', () => { clearInterval(timer); d.remove(); open = null; done(yes); });
    d.showModal(); if (ask) question(); else which();
  }));
})();
