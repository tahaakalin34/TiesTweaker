/* The panel over a game, and (as overlay.html#hud) the small corner display. Both are ordinary windows on top: nothing is put into the game. */
(async function () {
  const { $, $$, esc } = AL, time = () => new Date().toLocaleTimeString(LANG.locale, { hour: '2-digit', minute: '2-digit' });
  if (location.hash === '#hud') {
    document.body.innerHTML = '<div class="corner"><div class="hud" id="hNums" hidden><span id="hSong"></span><span id="hPing"></span><span id="hRam"></span><b id="hTime"></b></div><div class="hud said" id="hSaid" hidden role="status"><p></p></div></div>';
    let gone; const said = t => { const s = $('#hSaid'); $('p', s).textContent = t; s.hidden = true; s.offsetWidth; s.hidden = false; clearTimeout(gone); gone = setTimeout(() => { s.hidden = true; }, 2400); };
    AL.on('say', said);
    const read = async () => {
      if (document.hidden) return;
      $('#hTime').textContent = time();
      const show = (await AL.invoke('get_prefs')).hud, [p, m] = await Promise.all([AL.invoke('pulse').catch(() => null), AL.invoke('media_now').catch(() => [])]), song = m.find(x => x.playing);
      $('#hNums').hidden = !(show && p && p.game);
      if (p) { $('#hPing').textContent = p.ping == null ? T('İnternet yok') : Math.round(p.ping) + ' ms'; $('#hRam').textContent = T`RAM %${p.load}`; }
      $('#hSong').textContent = song ? song.title : '';
    };
    const first = await AL.invoke('hud_ready'); if (first) said(first);
    await read(); setInterval(read, 4000); AL.on('prefs', read); return;
  }

  let prefs = await AL.invoke('get_prefs'), music, mixer, stage, song = null, timer, open = false;
  document.body.insertAdjacentHTML('afterbegin', `<div class="shade" id="shade"></div><aside class="panel" id="panel" aria-label="Overlay"><i class="glow" aria-hidden="true"></i><header class="phead"><span class="mark" aria-hidden="true"></span><div><b id="game"></b><small id="stats"></small></div><time id="time"></time></header>
    <p class="warn-box" id="warn" hidden></p><div class="pbody"><div class="music" id="player"></div><h2>${T`Ses`}</h2><div id="mixer"></div><div id="apps"></div><h2>${T`Hızlı işler`}</h2>
    <div class="qrow"><div>RAM<small id="ram"></small></div><button type="button" class="btn btn--sm" data-f id="empty">${T`RAM'i boşalt`}</button></div>
    <div class="qrow"><div>${T`Köşe göstergesi`}<small>${T`Oyundayken ping, RAM ve saat`}</small></div>${AL.sw(T('Köşe göstergesi'), prefs.hud, 'data-f id="hud"')}</div></div>
    <footer class="pfoot"><button type="button" class="btn btn--primary" data-f id="back">${T`Oyuna dön`}</button><button type="button" class="btn" data-f id="web">${T`Tarayıcı`}</button><button type="button" class="btn" data-f id="console">${T`Konsol`}</button></footer></aside>`);
  const fit = () => { const s = document.documentElement.style; s.setProperty('--k', innerHeight / 900); s.setProperty('--ph', $('.phead').offsetHeight + 'px'); s.setProperty('--pf', $('.pfoot').offsetHeight + 'px'); }; addEventListener('resize', fit); fit(); { const o = new ResizeObserver(fit); o.observe($('.phead')); o.observe($('.pfoot')); }
  const pins = () => { $('#apps').innerHTML = `<h2>${T`Uygulamalar`}</h2><div class="pins"><button type="button" class="app" data-f data-in="Discord">${AL.logo('Discord')}<span>Discord</span></button>${prefs.pins.filter(p => p.name !== 'Discord').slice(0, 7).map(p => `<button type="button" class="app" data-f data-app="${esc(p.id)}"><i data-icon="${esc(p.id)}">${esc(p.name[0])}</i><span>${esc(p.name)}</span></button>`).join('')}</div>`; AL.icons($('#apps')); };
  AL.paused = true; // nothing is read while the panel is closed
  const say = (t, bad = true) => { const m = $('#player .msg'); m.textContent = String(t || ''); m.classList.toggle('msg--bad', bad); };
  /** Shows Spotify's last song in the panel until something plays there. */
  const spotify = async () => { const l = await AL.invoke('media_now').catch(() => []), s = l.find(p => p.site === 'Spotify' && !p.last) || l.find(p => p.site === 'Spotify'); if (s) { await AL.invoke('media_choose', { id: s.id }); music.refresh(); } };
  stage = AL.stage({ say, spotify, song: () => song, changed: () => {}, hide: () => hide(true) });
  music = AL.music($('#player'), { big: true, onArt: s => AL.glow($('.panel>.glow'), s), onOpen: () => hide(true), onSong: p => { song = p; stage.song(); }, inside: async (url, name) => { await stage.open(url, name); if (name === 'Spotify') await spotify(); } }); mixer = AL.mixer($('#mixer')); pins();

  const pulse = async () => { $('#time').textContent = time(); try { const p = await AL.invoke('pulse'); $('#game').textContent = p.game || 'Ties Tweaker'; $('#stats').textContent = [p.ping == null ? T('İnternet yok') : `${Math.round(p.ping)} ms`, p.battery == null ? '' : T`%${p.battery} pil`].filter(Boolean).join(', '); if (!$('#empty').disabled && !$('#ram').dataset.done) $('#ram').textContent = T`%${p.load} dolu, ${AL.mb(p.availableMb)} boş`; } catch (e) {} };
  const nav = AL.nav({ scope: () => document.body, back: () => stage.back() || hide(), busy: () => !open, first: () => { if (stage.on) return $('.inside [data-f]:not([data-tab])') || $('.inside [data-f]'); const p = $('#player'); return p.classList.contains('empty-now') ? $('[data-src]', p) : $('[data-do=toggle]', p); } });
  let gone = null;
  async function hide(keep = false) {
    if (!open) return; open = false; AL.paused = true; stage.wake(false); clearInterval(timer);
    document.body.classList.remove('shown'); AL.sound('back');
    await new Promise(r => setTimeout(r, AL.reduce ? 0 : 240));
    if (!open) gone = AL.invoke('overlay_close', { keepFocus: keep });
  }
  async function enter(covered) {
    open = true; gone = null; AL.paused = false; stage.wake(true); delete $('#ram').dataset.done; AL.showMark();
    const w = $('#warn'); w.hidden = !covered; w.textContent = covered ? T('Oyun tam ekranı tamamen kaplıyor, overlay açılınca simge durumuna inmiş olabilir. Oyunun görüntü ayarından "Çerçevesiz" ya da "Borderless" seç.') : '';
    fit(); requestAnimationFrame(() => document.body.classList.add('shown')); AL.sound('tab'); setTimeout(() => { if (open) AL.invoke('spot_warm').catch(() => {}); }, 300);
    music.refresh().then(() => nav.start()); mixer.refresh(); pulse(); clearInterval(timer); timer = setInterval(pulse, 5000);
    await AL.askBorderless(); if (open) nav.start();
  }
  AL.on('enter', enter); // Asked for again while it is still closing: it comes back.
  AL.on('leave', async () => { if (open) return hide(); if (!gone) return enter(false); await gone; AL.invoke('overlay_open'); });
  AL.on('prefs', p => { const same = JSON.stringify(p.pins) === JSON.stringify(prefs.pins); prefs = p; $('#hud').setAttribute('aria-checked', String(p.hud)); if (!same) pins(); });
  addEventListener('look', () => AL.showMark());
  $('#shade').addEventListener('click', () => hide());
  $('#panel').addEventListener('click', async e => {
    const b = e.target.closest('button'); if (!b) return;
    const fail = x => { AL.sound('error'); AL.toast(String(x)); };
    if (b.id === 'back') hide();
    else if (b.id === 'web') { try { await stage.open('https://www.google.com/', 'Web'); } catch (x) { fail(x); } }
    else if (b.id === 'console') { hide(true); AL.invoke('console_open').catch(fail); }
    else if (b.dataset.in) { try { await stage.open('https://discord.com/app', 'Discord'); } catch (x) { fail(x); } }
    else if (b.dataset.app) { try { await AL.invoke('launch_app', { id: b.dataset.app }); hide(true); } catch (x) { fail(x); } }
    else if (b.id === 'hud') { try { await AL.setPrefs({ hud: b.getAttribute('aria-checked') !== 'true' }); AL.sound('ok'); } catch (x) { fail(x); } }
    else if (b.id === 'empty') { b.disabled = true; const r = $('#ram'); r.textContent = T('Boşaltılıyor, iki kez ölçüyoruz…'); try { const x = await AL.invoke('ram_empty'); r.textContent = x.freedMb > 0 ? T`${AL.mb(x.freedMb)} açıldı` : T('Açılacak yer yokmuş'); } catch (x) { r.textContent = String(x); } r.dataset.done = 1; b.disabled = false; if (open) b.focus(); }
  });
  AL.invoke('overlay_ready');
})();
