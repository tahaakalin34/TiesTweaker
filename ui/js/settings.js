/* Ayarlar. Every row here changes something real; nothing is decoration. */
(function () {
  const { $, $$, esc } = AL;
  const SECTIONS = { look: T('Görünüm'), general: T('Genel'), games: T('Oyunlar'), receipts: T('Fiş ve alarm'), clips: T('Klip'), console: T('Konsol ve overlay'), media: T('Müzik ve video'), keys: T('Kısayollar'), web: T('Tarayıcı'), drivers: T('Sürücü'), measure: T('Ölçüm'), safety: T('Güvenlik§ayar'), data: T('Veri'), about: T('Hakkında') };
  AL.measure = () => { const m = AL.store.get('measure', {}), num = (v, d, a, b) => typeof v === 'number' && isFinite(v) ? AL.clamp(v, a, b) : d; return { seconds: num(m.seconds, 60, 5, 600), delay: num(m.delay, 5, 0, 30), limit: num(m.limit, 3, 1, 15) }; };
  AL.general = () => ({ start: 'checkup', askRisky: true, showRisky: false, driverCheck: true, gamesView: 'cover', ...AL.store.get('general', {}) });

  const NAMES = { tr: 'Türkçe', en: 'English', de: 'Deutsch', es: 'Español', fr: 'Français', it: 'Italiano' };
  AL.langPick = now => `<select id="lang" aria-label="${T`Dil`}"><option value="auto">${T`Otomatik`}</option>${Object.entries(NAMES).map(([v, n]) => `<option value="${v}" lang="${v}"${v === now ? ' selected' : ''}>${n}</option>`).join('')}</select>`;
  /** Every window draws itself again in the new language, this one too. */
  AL.setLang = async lang => { const was = LANG.code; await AL.setPrefs({ lang }); const x = await (await fetch('http://lang.localhost/')).json(); if (x.code !== was) { if (AL.side) AL.side(false); location.reload(); } };

  const row = (title, note, control, wide) => `<li class="${wide ? 'wide' : ''}" data-text="${esc((title + ' ' + note).toLocaleLowerCase(LANG.code))}"><div><h3>${title}</h3>${note ? `<p>${note}</p>` : ''}</div>${control}</li>`;
  const pick = (label, opts, now, attr) => `<div class="pick" role="group" aria-label="${label}">${opts.map(([v, n]) => `<button type="button" ${attr(v)} aria-pressed="${v === now}">${n}</button>`).join('')}</div>`;
  const look = (label, key, opts) => pick(label, opts, LOOK.now[key], v => `data-look='${JSON.stringify({ [key]: v })}'`);
  const range = (id, label, min, max, step, v, unit) => `<div class="range-row"><input type="range" id="${id}" aria-label="${label}" min="${min}" max="${max}" step="${step}" value="${v}"><output data-unit="${unit}">${v}${unit}</output></div>`;

  const KEYS = { toggle: [T('Çal ve duraklat'), T('Seçili kaynak için.')], next: [T('Sonraki'), ''], prev: [T('Önceki'), ''], up: [T('Sesi aç'), T('Sadece seçili kaynağın sesi değişir.')], down: [T('Sesi kıs'), ''], source: [T('Kaynağı değiştir'), T('Aynı anda birden çok yer çalıyorsa sıradakini seçer.')],
    youtube: ['YouTube', T('Hangi kaynak seçili olursa olsun yalnızca YouTube\'u çalar ya da duraklatır.')], twitch: ['Twitch', T('Yalnızca Twitch.')], kick: ['Kick', T('Yalnızca Kick.')], music: [T('Müzik'), T('Spotify, YouTube Music, Apple Music ve diğerleri.')] };
  const keyName = k => k ? k.split('+').map(x => ({ left: '←', right: '→', up: '↑', down: '↓', pgup: 'PgUp', pgdn: 'PgDn', space: T('Boşluk') }[x] || x[0].toUpperCase() + x.slice(1))).join(' + ') : T('Kapalı');
  AL.keyName = keyName;
  let keyState = {};
  const WRONG = { taken: T('Bu tuşları başka bir program kullanıyor.'), types: T('Bu tuşlar klavyende bir karakter yazıyor (AltGr), başka bir tuş seç.') };
  const keyRow = (id, title, note, key, tryIt) => row(title, `${note}${WRONG[keyState[id]] ? ` <b class="bad">${WRONG[keyState[id]]}</b>` : ''}`, `<div class="keyset">${tryIt ? `<button type="button" class="btn btn--sm" data-try="${id}">${T`Dene`}</button>` : ''}<button type="button" class="btn btn--sm keycap" data-key="${id}" aria-label="${T`${title} kısayolu`}">${keyName(key)}</button></div>`);
  const gentle = p => row(T('Sesleri yumuşat'), T('Daha kısık, daha pes ve kısa sesler. Kulağı yormaz.'), AL.sw(T('Sesleri yumuşat'), p.gentle, 'data-pref="gentle"'));
  let access = { state: 'off', wanted: false }, warm = null;
  /** A pressed key as Windows names it. */
  const keyFrom = e => { const c = e.keyCode, k = (c >= 65 && c <= 90) || (c >= 48 && c <= 57) ? String.fromCharCode(c).toLowerCase() : c >= 112 && c <= 123 ? 'f' + (c - 111) : { 32: 'space', 33: 'pgup', 34: 'pgdn', 35: 'end', 36: 'home', 37: 'left', 38: 'up', 39: 'right', 40: 'down' }[c]; return k && [e.ctrlKey && 'ctrl', e.altKey && 'alt', e.shiftKey && 'shift', k].filter(Boolean).join('+'); };

  function body(sec, p) {
    const l = LOOK.now, g = AL.general(), m = AL.measure(), basic = l.style === 'basic';
    return {
      look: () => row(T('Tema'), T('Basic sade ve modern. Arcade bizim özel temalarımız. Kendi temanı Temalar sayfasında yaparsın.'), '<div class="picker"></div>', true)
        + (basic ? row(T('Özel vurgu rengi'), T('Seçince vurgu rengi buna geçer.'), `<input type="color" id="custom" value="${l.custom}" aria-label="${T`Özel vurgu rengi`}">`)
          + (l.mode === 'dark' ? row(T('Arka plan'), T('Tam siyah, OLED ekranda pikselleri tamamen kapatır.'), look(T('Arka plan'), 'ground', [['black', T('Tam siyah')], ['coal', T('Kömür')]])) : '')
          + row(T('Köşe yuvarlaklığı'), '', range('radius', T('Köşe yuvarlaklığı'), 0, 20, 1, l.radius, ' px')) : '')
        + row(T('Menünün yeri'), T('Dar pencerede menü kendiliğinden üste geçer.'), look(T('Menünün yeri'), 'nav', [['side', T('Solda')], ['rail', T('Solda dar')], ['top', T('Üstte')]]))
        + row(T('Yazı boyutu'), '', range('scale', T('Yazı boyutu'), 85, 130, 5, l.scale, '%'))
        + row(T('Yoğunluk'), T('Sıkı görünümde ekrana daha çok şey sığar.'), look(T('Yoğunluk'), 'density', [['normal', T('Rahat')], ['tight', T('Sıkı')]]))
        + row(T('Tema geçişi'), T('Yayılma, tıkladığın yerden başlar.'), look(T('Tema geçişi'), 'effect', [['circle', T('Yayılma')], ['fade', T('Yumuşak')], ['off', T('Kapalı')]]))
        + (l.effect === 'off' ? '' : row(T('Geçiş hızı'), T('Geçiş bitmeden yeni tema seçilemez.'), look(T('Geçiş hızı'), 'speed', [['fast', T('Hızlı')], ['normal', T('Normal')], ['slow', T('Yavaş')]]))),
      general: () => row(T('Dil'), T('Otomatik, Windows\'un dilini kullanır.'), AL.langPick(p.lang))
        + row(T('Açılış sayfası'), '', `<select id="start" aria-label="${T`Açılış sayfası`}">${[['checkup', 'Check-up'], ['bench', T('Tweak Tezgâhı')], ['hardware', T('Donanım')], ['games', T('Oyunlar')], ['startup', T('Açılış Programları')], ['proof', T('Kanıt Makinesi')], ['ram', T('Akıllı RAM')], ['lag', T('Lag Azaltıcı')]].map(([v, n]) => `<option value="${v}"${v === g.start ? ' selected' : ''}>${n}</option>`).join('')}</select>`)
        + row(T('Windows ile başlat'), T('Pencere açmadan, saatin yanındaki simgede başlar.'), AL.sw(T('Windows ile başlat'), p.autostart, 'data-auto'))
        + row(T('Pencereyi kapatınca çalışmaya devam et'), T('Oyun profilleri böylece hep hazır olur. Çıkmak için saatin yanındaki simgeye sağ tıkla.'), AL.sw(T('Pencereyi kapatınca çalışmaya devam et'), p.closeToTray, 'data-pref="closeToTray"'))
        + row(T('Düğme sesleri'), T('Her temanın kendi sesi var.'), pick(T('Düğme sesleri'), [['all', T('Üstüne gelince de')], ['click', T('Sadece basınca')], ['off', T('Kapalı')]], p.clicks, v => `data-ck="${v}"`))
        + (p.clicks === 'off' ? '' : row(T('Ses düzeyi'), T('Konsol sesleriyle ortak.'), range('volume', T('Ses düzeyi'), 0, 100, 5, p.volume, '%')))
        + (p.clicks === 'off' && !p.consoleSounds ? '' : gentle(p))
        + row(T('Tanıtım'), T('İlk açılıştaki kısa gezinti.'), `<button type="button" class="btn btn--sm" id="toTour">${T`Yeniden göster`}</button>`)
        + row(T('Otomatik kurulum'), T('Üç soru sorar, sana uygun ayarların listesini çıkarır. Onaylamadan bir şey değişmez.'), `<button type="button" class="btn btn--sm" data-setup>${T`Başlat`}</button>`),
      drivers: () => row(T('Yeni sürücüye kendiliğinden bak'), T('Günde bir kez üreticinin sitesine sorar. NVIDIA\'ya yalnızca kart modelin ve Windows sürümün gider.'), AL.sw(T('Yeni sürücüye kendiliğinden bak'), g.driverCheck, 'data-gen="driverCheck"'))
        + row(T('Sürücü sayfası'), T('Hiçbir sürücü kendiliğinden kurulmaz.'), `<a class="btn btn--sm" href="#hardware">${T`Donanım`}</a>`),
      games: () => row(T('Otomatik oyun modu'), T('Oyun açılınca profilini uygular, kapanınca geri alır.'), AL.sw(T('Otomatik oyun modu'), p.autoGames, 'data-pref="autoGames"'))
        + row(T('Pildeyken uygulama'), T('Laptop prize takılı değilse profili atlar.'), AL.sw(T('Pildeyken uygulama'), p.skipOnBattery, 'data-pref="skipOnBattery"'))
        + row(T('Oyun kontrol aralığı'), T('Kısa aralık daha çabuk fark eder.'), pick(T('Oyun kontrol aralığı'), [2, 3, 5, 10].map(n => [n, T`${n} sn`]), p.interval, v => `data-int="${v}"`))
        + row(T('Çerçevesiz tam ekran'), T('Overlay\'in üstte görünmesi için oyun penceresini açılışta çevirir. Oyun başına değiştirebilirsin. Hile korumalı oyunlara dokunulmaz.'), pick(T('Çerçevesiz tam ekran'), [['all', T('Tüm oyunlar')], ['off', T('Kapalı')], ['ask', T('Sor')]], p.borderless, v => `data-bl="${v}"`))
        + row(T('Oyun açılınca kapanacak programlar'), p.closeList.length ? esc(p.closeList.join(', ')) : T('Listen boş.'), `<a class="btn btn--sm" href="#ram">${T`Akıllı RAM`}</a>`)
        + row(T('Sıcaklık uyarısı'), `${T`Ekran kartı oyunda yarım dakika boyunca sınırın üstünde kalırsa haber verir.${warm && warm.degrees ? ` ${T`Şu an ${warm.degrees}°.`}` : ''} İşlemcinin sıcaklığını Windows vermediği için o izlenmez.`}`, AL.sw(T('Sıcaklık uyarısı'), p.heat, 'data-pref="heat"'))
        + (p.heat ? row(T('Uyarı sınırı'), warm ? `${T`Otomatik, kartının kendi sınırının biraz altı${warm.own ? '' : `: ${warm.limit}°`}.`}` : '', pick(T('Uyarı sınırı'), [[0, T('Otomatik')], [80, '80°'], [85, '85°'], [90, '90°']], p.heatAt, v => `data-ht="${v}"`)) : '')
        + row(T('Bütün oyunlarda ses'), T('Oyun açılınca geçerli olur, kapanınca eski hâline döner. Oyunun kendi ses profili varsa o önce gelir.'), '<div id="mixAll"></div>', true),
      clips: () => row(T('Klip kaydı'), T('Oyun açıkken son saniyeleri bellekte tutar, kısayola basınca dosyaya yazar. Görüntüyü ekran kartının kodlayıcısı sıkıştırır. Oyunun içine girmez, ama hile koruması firmalarının resmî bir onayı da yok.'), AL.sw(T('Klip kaydı'), p.clips, 'data-pref="clips"'))
        + keyRow('clip', T('Klip kısayolu'), '', p.clipKey)
        + row(T('Uzunluk'), `${T`Bellekte en çok ${Math.round(p.clipSeconds * ({ 720: 5.5, 1080: 12, 1440: 21, 0: 21 }[p.clipHeight]) * p.clipFps / 60 / 8)} MB civarı yer tutar.`}`, pick(T('Klip uzunluğu'), [[15, T`${15} sn`], [30, T`${30} sn`], [60, T`${1} dk`], [120, T`${2} dk`]], p.clipSeconds, v => `data-cs="${v}"`))
        + row(T('Görüntü'), T('Oyunun çizdiğinden büyüğe çıkmaz.'), pick(T('Klip görüntüsü'), [[720, '720p'], [1080, '1080p'], [1440, '1440p'], [0, T('Oyundaki gibi')]], p.clipHeight, v => `data-ch="${v}"`))
        + row(T('Kare hızı'), T('30 FPS kartı daha az yorar.'), pick(T('Klip kare hızı'), [[60, '60'], [30, '30']], p.clipFps, v => `data-cf="${v}"`))
        + row(T('Mikrofonum da olsun'), T('Kapalıyken klipte sadece hoparlörden çıkan ses var. Açıkken Windows mikrofon simgesi gösterir.'), AL.sw(T('Mikrofonum da olsun'), p.clipMic, 'data-pref="clipMic"'))
        + row(T('Bütün klipler'), '', `<a class="btn btn--sm" href="#clips">${T`Klipler`}</a>`),
      receipts: () => { const [t, n, b] = AL.fpsText(access); return row(T('Seans fişi'), T('Oyun kapanınca süre, sıcaklık ve arkada çalışanlar. 3 dakikadan kısa oyunlar sayılmaz.'), pick(T('Seans fişi'), [['show', T('Köşede göster')], ['quiet', T('Sadece kaydet')], ['off', T('Kapalı')]], p.receipts, v => `data-rc="${v}"`))
        + (p.receipts === 'off' ? '' : row(t, n, `<button type="button" class="btn btn--sm" id="fpsSw">${b}</button>`))
        + row(T('Düşüş Alarmı'), T('Bir oyun önceki en az 3 seansına ya da ölçümüne göre yavaşsa haber verir ve arada ne değiştiğini gösterir.'), AL.sw(T('Düşüş Alarmı'), p.alarm, 'data-pref="alarm"'))
        + (p.alarm ? row(T('Alarm eşiği'), T('Bundan küçük düşüşler sayılmaz. FPS\'i zaten çok oynayan oyunlarda eşik kendiliğinden yükselir.'), range('alarmAt', T('Alarm eşiği'), 5, 30, 1, p.alarmAt, '%')) : '')
        + row(T('Bütün fişler'), '', `<a class="btn btn--sm" href="#sessions">${T`Seans Fişleri`}</a>`); },
      console: () => row(T('Konsol modu'), T('Tam ekran, gamepad ya da klavye ile. Oyun başlatma, müzik, uygulamalar ve tarayıcı.'), `<button type="button" class="btn btn--sm btn--primary" id="toConsole">${T`Konsolu aç`}</button>`)
        + keyRow('console', T('Konsol kısayolu'), '', p.consoleKey)
        + row(T('Uygulama konsolda açılsın'), '', AL.sw(T('Uygulama konsolda açılsın'), p.consoleStart, 'data-pref="consoleStart"'))
        + row(T('Oyun kapanınca konsola dön'), '', AL.sw(T('Oyun kapanınca konsola dön'), p.consoleBack, 'data-pref="consoleBack"'))
        + row(T('Konsol sesleri'), T('Konsol ve overlay açılırken, gezinirken çalar. Normalde kapalıdır.'), AL.sw(T('Konsol sesleri'), p.consoleSounds, 'data-pref="consoleSounds"'))
        + (p.consoleSounds ? gentle(p) + row(T('Konsol ses düzeyi'), '', range('volume2', T('Konsol ses düzeyi'), 0, 100, 5, p.volume, '%')) : '')
        + row(T('Oyun içi overlay'), T('Ayrı bir penceredir, oyuna kod sokmaz.'), AL.sw(T('Oyun içi overlay'), p.overlay, 'data-pref="overlay"'))
        + (p.overlay ? keyRow('overlay', T('Overlay kısayolu'), '', p.overlayKey) + row(T('Gamepad ile aç'), T('View ve Menu tuşlarını yarım saniye basılı tut.'), AL.sw(T('Gamepad ile aç'), p.padOverlay, 'data-pref="padOverlay"')) : '')
        + row(T('Köşe göstergesi'), T('Oyundayken ping, RAM, şarkı ve saat. Tıklamalar içinden geçer.'), AL.sw(T('Köşe göstergesi'), p.hud, 'data-pref="hud"')),
      media: () => row(T('Çalanlar'), T('PC\'de ne çalıyorsa yandaki oynatıcıda. Hiçbir hesaba girmen gerekmez.'), `<button type="button" class="btn btn--sm btn--primary" id="toSide">${T`Oynatıcıyı aç`}</button>`)
        + row(T('Ayrı ayrı yönetmek için'), T('Windows her tarayıcı için tek kaynak bildirir. YouTube, Twitch, Kick ve müziği aynı anda ayrı ayrı yönetmek istersen onları buradan aç: her biri ayrı bir satır olur ve videoyu uygulamada izlersin. Başka tarayıcıda açık olanı "Uygulamaya al" ile getirirsin.'), `<button type="button" class="btn btn--sm" id="toWeb">${T`Tarayıcıyı aç`}</button>`),
      keys: () => row(T('Medya kısayolları'), T('Oyunun içindeyken de çalışır. Basınca köşede kısa bir yazı çıkar.'), AL.sw(T('Medya kısayolları'), p.mediaKeys, 'data-pref="mediaKeys"'))
        + (p.mediaKeys ? Object.entries(KEYS).map(([k, [t, n]]) => keyRow(k, t, n, p.keys[k], true)).join('') : '')
        + keyRow('console', T('Konsol modu'), '', p.consoleKey) + (p.overlay ? keyRow('overlay', T('Oyun içi overlay'), '', p.overlayKey) : '') + (p.clips ? keyRow('clip', T('Klip al'), '', p.clipKey) : ''),
      web: () => row(T('Reklamları engelle'), T('uBlock Origin Lite ile. Spotify, reklam engelleyen hesapları kapattığı için orada kapalı kalır.'), AL.sw(T('Reklamları engelle'), p.blockAds, 'data-pref="blockAds"'))
        + row(T('Tarayıcı'), T('Google ve Spotify hesabına sitelerin kendi sayfasında girersin. Şifreni uygulama görmez.'), `<button type="button" class="btn btn--sm" id="toWeb">${T`Tarayıcıyı aç`}</button>`)
        + row(T('Hesaplarını getir'), T('Spotify, YouTube, Kick ve Twitch oturumlarını kullandığın tarayıcıdan getirir ya da bir kez giriş yapmana yardım eder.') + (p.browserFrom ? ` ${T`Seçtiğin: ${AL.esc(p.browserFrom)}.`}` : ''), `<button type="button" class="btn btn--sm" id="toAccounts">${T`Getir`}</button>`)
        + row(T('Girişleri ve geçmişi sil'), T('Tarayıcıdaki tüm hesaplardan çıkar, son çalan şarkıları da unutur. Geri alınamaz.'), `<button type="button" class="btn btn--sm" id="forget">${T`Hepsini sil`}</button>`),
      measure: () => row(T('Ölçüm süresi'), T('Uzun ölçüm daha güvenilir sonuç verir.'), range('m-seconds', T('Ölçüm süresi'), 15, 300, 15, m.seconds, T(' sn')))
        + row(T('Başlamadan önce bekle'), T('İzni verdikten sonra oyuna dönmen için.'), range('m-delay', T('Başlamadan önce bekle'), 0, 30, 1, m.delay, T(' sn')))
        + row(T('Şans payı'), T('Bundan küçük farklara "Fark yok" denir.'), range('m-limit', T('Şans payı'), 1, 15, 1, m.limit, '%')),
      safety: () => row(T('Riskli rafı açık göster'), T('Tweak Tezgâhı\'nda riskli ayarlar kapalı bir düğmenin arkasında durur.'), AL.sw(T('Riskli rafı açık göster'), g.showRisky, 'data-gen="showRisky"'))
        + row(T('Riskli ayarda önce sor'), T('Oyununda test etmeyi önerir, açmadan önce emin olup olmadığını sorar.'), AL.sw(T('Riskli ayarda önce sor'), g.askRisky, 'data-gen="askRisky"'))
        + row(T('Bütün değişiklikler'), T('Tek tek ya da topluca geri almak için.'), `<a class="btn btn--sm" href="#log">${T`Tamirci Günlüğü`}</a>`),
      data: () => row(T('Veri klasörü'), `<span class="path">${esc(p.folder)}</span>`, `<button class="btn btn--sm" id="folder">${T`Klasörü aç`}</button>`)
        + row(T('Topluluk sunucusu'), T('Boşsa bizimki kullanılır. Kendi sunucunu kurduysan https ile başlayan adresini yaz.'), `<input type="url" id="cloud" value="${esc(p.cloud)}" placeholder="https://" aria-label="${T`Topluluk sunucusunun adresi`}" spellcheck="false">`)
        + row(T('Ayarları taşı'), T('Kodu kopyala, başka bir bilgisayarda aynı yere yapıştır. Oyun profilleri ve günlük dahil değildir.'), `<div class="move"><textarea id="code" rows="3" spellcheck="false" aria-label="${T`Ayar kodu`}"></textarea><div class="bar"><button class="btn btn--sm" id="copy">${T`Kopyala`}</button><button class="btn btn--sm" id="load">${T`Koddan yükle`}</button></div></div>`, true)
        + row(T('Uygulama ayarlarını sıfırla'), T('Görünüm, genel, oyun ve ölçüm ayarları ilk hâline döner. Windows ayarlarına, profillere ve günlüğe dokunmaz.'), `<button class="btn btn--sm" id="reset">${T`Sıfırla`}</button>`),
      about: () => row('Ties Tweaker', T`Sürüm ${esc(p.version)}. Ücretsiz ve açık kaynak, GPLv3 lisanslı. Hesap, reklam ve telemetri yok.`, `<div class="bar"><button class="btn btn--sm" data-page="releases">${T`Yeni sürüme bak`}</button><button class="btn btn--sm" data-page="code">${T`Kaynak kod`}</button><button class="btn btn--sm" data-page="issues">${T`Hata bildir`}</button></div>`)
        + row(T('İnternet'), T('Sürücü için NVIDIA ya da AMD\'nin sitesine, ping ve hız ölçümü için Cloudflare ve Amazon sunucularına, reklam engelleyici için GitHub\'a bağlanır. Topluluk sayfasını açarsan topluluk sunucusuna da bağlanır, oraya sadece paylaştığın tema, takma adın, beğenilerin ve rastgele bir anahtar gider. Tarayıcıda açtığın siteler dışında başka yere bağlanmaz.'), '')
        + row('PresentMon 2.6.1', T('FPS ölçümünü Intel\'in açık kaynak aracı yapar. MIT lisansı, telif hakkı Intel Corporation.'), '')
        + row('uBlock Origin Lite', T('Reklam engelleyiciyi Raymond Hill ve uBlock Origin ekibi yapar, GPLv3 lisanslıdır. Resmî sürümü değiştirilmeden GitHub\'dan iner, dosyanın bozulmadığı SHA-256 ile kontrol edilir.'), '')
    }[sec]();
  }

  AL.pages.settings = async (main, sec) => {
    let volT, alarmT;
    // What belongs to this PC (programs, pins) stays out of the settings code and of a reset.
    const { pins, closeList, music, sessionFps, asked, mix, nick, cloud, ...defaults } = await AL.invoke('default_prefs');
    let p = await AL.invoke('get_prefs'); keyState = await AL.invoke('hotkeys', { reload: false }); access = await AL.invoke('session_access'); warm = await AL.invoke('heat_now').catch(() => null);
    let at = SECTIONS[sec] ? sec : 'look', q = '';
    main.innerHTML = `<h1>${T`Ayarlar`}</h1><div class="bar"><input type="search" id="sq" placeholder="${T`Ayarlarda ara`}" aria-label="${T`Ayarlarda ara`}"></div>
      <nav class="tabs" aria-label="${T`Ayar bölümleri`}">${Object.entries(SECTIONS).map(([k, n]) => `<a href="#settings/${k}" data-tab="${k}">${n}</a>`).join('')}</nav><p class="msg" role="status" id="sm"></p><div id="sb"></div>`;
    const msg = (t, bad) => { const x = $('#sm', main); x.textContent = t || ''; x.classList.toggle('msg--bad', !!bad); };
    const put = async patch => { try { p = { ...p, ...await AL.setPrefs(patch) }; msg(); } catch (e) { msg(String(e), true); } draw(); };
    const code = () => JSON.stringify({ ties: 1, look: LOOK.now, general: AL.general(), measure: AL.measure(), prefs: Object.fromEntries(Object.keys(defaults).map(k => [k, p[k]])) });

    function draw() {
      const box = $('#sb', main), focus = box.contains(document.activeElement) && (document.activeElement.id ? '#' + document.activeElement.id : document.activeElement.getAttribute('aria-label') && `[aria-label="${document.activeElement.getAttribute('aria-label')}"]`);
      $$('[data-tab]', main).forEach(a => a.dataset.tab === at && !q ? a.setAttribute('aria-current', 'page') : a.removeAttribute('aria-current'));
      box.innerHTML = (q ? Object.keys(SECTIONS) : [at]).map(s => `<section class="rack">${q ? `<h2>${SECTIONS[s]}</h2>` : ''}<ul class="rows">${body(s, p)}</ul></section>`).join('');
      $$('.picker', box).forEach(x => x.innerHTML = AL.pickerHTML());
      if (q) {
        $$('.rows>li', box).forEach(li => { if (!li.dataset.text.includes(q)) li.remove(); });
        $$('.rack', box).forEach(r => { if (!$('li', r)) r.remove(); });
        if (!$('li', box)) box.innerHTML = `<div class="card empty">${T`Böyle bir ayar yok.`}</div>`;
      }
      if (focus) { const f = $(focus, box); if (f) f.focus({ preventScroll: true }); }
      const on = (s, ev, fn) => $$(s, box).forEach(x => x.addEventListener(ev, e => fn(x, e)));
      const slide = (id, fn) => on('#' + id, 'input', x => { const o = x.nextElementSibling; o.textContent = x.value + o.dataset.unit; fn(+x.value); });
      slide('radius', v => quiet({ radius: v })); slide('scale', v => quiet({ scale: v }));
      for (const k of ['seconds', 'delay', 'limit']) slide('m-' + k, v => AL.store.set('measure', { ...AL.measure(), [k]: v }));
      on('#custom', 'input', x => quiet({ custom: x.value, accent: 'custom' }));
      on('#custom', 'change', draw);
      on('[data-gen]', 'click', x => { const g = AL.general(); AL.store.set('general', { ...g, [x.dataset.gen]: !g[x.dataset.gen] }); draw(); });
      on('#lang', 'change', x => AL.setLang(x.value));
      on('#start', 'change', x => AL.store.set('general', { ...AL.general(), start: x.value }));
      on('[data-pref]', 'click', async x => { await put({ [x.dataset.pref]: !p[x.dataset.pref] }); if (x.dataset.pref === 'alarm') AL.alarmDot(); if (x.dataset.pref === 'gentle' || (x.dataset.pref === 'consoleSounds' && p.consoleSounds)) AL.sound('open', true); if (['overlay', 'mediaKeys', 'clips'].includes(x.dataset.pref)) { keyState = await AL.invoke('hotkeys', { reload: true }); draw(); } });
      on('[data-bl]', 'click', x => put({ borderless: x.dataset.bl }));
      for (const id of ['volume', 'volume2']) slide(id, v => { clearTimeout(volT); volT = setTimeout(async () => { try { p = { ...p, ...await AL.setPrefs({ volume: v }) }; AL.sound('ok', true); } catch (e) { msg(String(e), true); } }, 200); });
      slide('alarmAt', v => { clearTimeout(alarmT); alarmT = setTimeout(async () => { try { p = { ...p, ...await AL.setPrefs({ alarmAt: v }) }; AL.alarmDot(); } catch (e) { msg(String(e), true); } }, 200); });
      on('[data-rc]', 'click', x => put({ receipts: x.dataset.rc }));
      for (const [a, k] of [['cs', 'clipSeconds'], ['ch', 'clipHeight'], ['cf', 'clipFps'], ['ht', 'heatAt']]) on(`[data-${a}]`, 'click', x => put({ [k]: +x.dataset[a] }));
      if ($('#mixAll', box)) AL.mix($('#mixAll', box), p.mix, async m => { p = { ...p, ...await AL.setPrefs({ mix: m }) }; });
      on('#cloud', 'change', async x => { const want = x.value.trim(); await put({ cloud: want }); if (want && !p.cloud) msg(T('Adres https ile başlamalı ve sadece sunucunun adı olmalı.')); });
      on('[data-ck]', 'click', x => put({ clicks: x.dataset.ck }));
      on('#fpsSw', 'click', async x => { const n = await AL.fpsSwitch(x, access); if (n) { access = n; p.sessionFps = n.wanted; } draw(); });
      on('#toSide', 'click', () => AL.side(true));
      on('#toTour', 'click', () => AL.tour());
      on('#toAccounts', 'click', async () => { const p0 = await AL.invoke('get_prefs'); await AL.accounts(!p0.browserFrom); AL.route(); });
      on('#toConsole', 'click', (x, e) => AL.enterConsole(e));
      on('#toWeb', 'click', () => AL.invoke('web_state').then(s => AL.invoke('web_open', { url: s.tabs.length ? null : 'https://www.youtube.com/', big: false })).catch(e => msg(String(e), true)));
      on('#forget', 'click', async () => { if (await AL.ask(T('Tüm girişler silinsin mi?'), T('Tarayıcıdaki hesaplardan çıkılır, çerezler ve geçmiş silinir. Geri alınamaz.'), T('Çık ve sil'))) try { await AL.invoke('web_forget'); msg(T('Tarayıcı sıfırlandı.')); } catch (e) { msg(String(e), true); } });
      on('[data-try]', 'click', x => AL.invoke('hotkey_try', { name: x.dataset.try }));
      on('[data-key]', 'click', x => capture(x));
      on('[data-int]', 'click', x => put({ interval: +x.dataset.int }));
      on('[data-auto]', 'click', async () => { try { await AL.invoke('set_autostart', { on: !p.autostart }); msg(); } catch (e) { msg(String(e), true); } p = await AL.invoke('get_prefs'); draw(); });
      main.querySelectorAll('[data-page]').forEach(b => { b.onclick = () => AL.invoke('project_page', { what: b.dataset.page }).catch(e => msg(String(e), true)); });
      on('#folder', 'click', () => AL.invoke('open_folder').catch(e => msg(String(e), true)));
      on('#code', 'focus', x => x.select());
      if ($('#code', box)) $('#code', box).value = code();
      on('#copy', 'click', x => AL.copy(code(), x));
      on('#load', 'click', async (x, e) => {
        let d; try { d = JSON.parse($('#code', box).value); } catch (_) {}
        if (!d || d.ties !== 1) return msg(T('Bu bir Ties Tweaker ayar kodu değil.'), true);
        const G = AL.general(), g = d.general || {};
        AL.store.set('measure', d.measure || {});
        AL.store.set('general', { start: AL.pages[g.start] ? g.start : G.start, askRisky: g.askRisky !== false, showRisky: g.showRisky === true, driverCheck: g.driverCheck !== false, gamesView: g.gamesView === 'list' ? 'list' : 'cover' });
        const r = d.prefs || {};
        await put(Object.fromEntries(Object.keys(defaults).filter(k => k in r && typeof r[k] === typeof defaults[k]).map(k => [k, r[k]]))); keyState = await AL.invoke('hotkeys', { reload: true });
        await AL.setLook(LOOK.clean(d.look), e); draw(); msg(T('Ayarlar yüklendi.'));
      });
      on('#reset', 'click', async (x, e) => {
        if (!x.dataset.sure) { x.dataset.sure = 1; x.textContent = T('Emin misin? Sıfırla'); return; }
        AL.store.set('measure', {}); AL.store.set('general', {});
        await put({ ...defaults, borderless: p.borderless }); keyState = await AL.invoke('hotkeys', { reload: true });
        await AL.setLook({ ...LOOK.DEFAULTS }, e); draw(); msg(T('Uygulama ayarları sıfırlandı.'));
      });
    }
    /** Waits for the new keys. Esc gives up, Delete switches the shortcut off. */
    async function capture(b) {
      const id = b.dataset.key, main2 = ['console', 'overlay', 'clip'].includes(id);
      b.textContent = T('Tuşlara bas…'); b.classList.add('listening'); await AL.invoke('hotkeys_rest');
      const end = async patch => { removeEventListener('keydown', press, true); b.removeEventListener('blur', cancel); if (patch) await put(patch); keyState = await AL.invoke('hotkeys', { reload: true }); draw(); const n = $(`[data-key="${id}"]`, main); if (n) n.focus({ preventScroll: true }); };
      const cancel = () => end(), set = k => end(main2 ? { [id + 'Key']: k } : { keys: { ...p.keys, [id]: k } });
      const press = e => {
        e.preventDefault(); e.stopPropagation(); if (['Control', 'Alt', 'Shift', 'Meta', 'AltGraph'].includes(e.key)) return;
        if (e.key === 'Escape') return end(); if (!main2 && ['Delete', 'Backspace'].includes(e.key)) return set('');
        const k = keyFrom(e); if (!k) return; if (!k.includes('+')) { b.textContent = T('Ctrl, Alt ya da Shift ekle'); return; } set(k);
      };
      addEventListener('keydown', press, true); b.addEventListener('blur', cancel);
    }
    /** Sliders follow the hand, so they skip the animation and the redraw. */
    function quiet(patch) { LOOK.save(patch); LOOK.apply(LOOK.now); }
    main.addEventListener('look', draw);
    $('#sq', main).addEventListener('input', e => { q = e.target.value.trim().toLocaleLowerCase(LANG.code); draw(); });
    draw();
  };
  AL.onLook(() => { const m = $('#main').firstElementChild; if (m) m.dispatchEvent(new Event('look')); });
})();
