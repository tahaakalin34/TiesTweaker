/* Page switching. Each page registers AL.pages[id] = async (main, arg) => {} */
(function () {
  const { $, $$, esc } = AL;
  let run = 0;
  async function route() {
    const [id, raw] = location.hash.slice(1).split('/');
    let arg; try { arg = raw && decodeURIComponent(raw); } catch (e) {}
    const page = AL.pages[id] ? id : AL.pages[AL.general().start] ? AL.general().start : 'checkup', mine = ++run;
    $$('#nav a').forEach(a => a.getAttribute('href') === '#' + page ? a.setAttribute('aria-current', 'page') : a.removeAttribute('aria-current'));
    // Render off-screen, so a slow page can never overwrite a newer one.
    const box = document.createElement('div');
    try { await AL.pages[page](box, arg); }
    catch (e) { box.innerHTML = `<div class="card"><h2>${T`Bu bölüm açılamadı`}</h2><p>${esc(e && e.message || e)}</p></div>`; }
    if (mine !== run) return;
    $('#main').replaceChildren(box);
    const target = arg && box.querySelector(`[data-id="${CSS.escape(arg)}"]`);
    if (target) { target.scrollIntoView({ block: 'center' }); target.classList.add('pointed'); } else $('#view').scrollTo(0, 0);
  }
  AL.route = route;
  AL.initThemes();
  window.__TAURI__.event.listen('session', ({ payload: s }) => {
    AL.toast(s.active ? `${T`${s.name} açıldı, profili devrede.`}${s.errors.length ? ` ${T`Uygulanamayan:`} ` + s.errors.join(', ') : ''}` : T`${s.name} kapandı, ayarlar eski hâline döndü.`);
    if (/^#(games|bench|log)/.test(location.hash)) route();
  });
  addEventListener('hashchange', route);
  document.addEventListener('click', e => { if (e.target.closest('[data-setup]')) AL.setup(); });
  AL.on('heat', h => AL.toast(T`${h.name}: ekran kartı ${h.degrees}°, sınırın ${h.limit}°. ${h.laptop ? T('Oyunun sayfasından Serin mod ya da FPS sınırı seçebilirsin.') : T('Fanlara bak ya da oyunun sayfasından FPS sınırı koy.')}`));
  setTimeout(AL.driverNews, 4000);
  $('#main').innerHTML = `<p class="muted">${T`Makine inceleniyor…`}</p>`;
  route();
  // Spotify gets ready behind this window, for those who use it here: later it is there at once.
  const warm = () => { if (document.hidden) document.addEventListener('visibilitychange', () => setTimeout(warm, 600), { once: true }); else AL.invoke('spot_warm').catch(() => {}); };
  Promise.race([FONTS, new Promise(r => setTimeout(r, 2000))]).then(() => AL.invoke('main_ready')).then(() => { AL.trialReminder(); AL.welcome(); setTimeout(warm, 1200); });
})();
