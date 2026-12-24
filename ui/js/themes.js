/* Temalar: the workshop, where the whole app is the preview, and the community, where themes are shared and liked. */
(function () {
  const { $, $$, esc } = AL, LETTERS = { bg: T('Zemin'), card: T('Kart'), text: T('Yazı'), line: T('Çizgi'), accent: T('Vurgu'), accent2: T('İkinci vurgu') };
  const BASE = [['flat', T('Sade')], ['retro', 'Retro']], PATTERN = [['none', T('Düz')], ['dots', T('Nokta')], ['grid', T('Kareli')], ['lines', T('Cetvel')], ['slant', T('Eğik')], ['stars', T('Yıldız')]];
  const SOUND = [['modern', T('Yumuşak')], ['sepia', T('Kum saati')], ['light', T('Güneş')], ['dark', T('Ay')], ['larp', T('Kuru kafa')], ['witch', T('Büyü')]];
  const make = (name, base, bg, card, text, line, accent, accent2, pattern, sound, radius = 8) => ({ v: 1, name, base, bg, card, text, line, accent, accent2, pattern, sound, radius, icon: '' });
  const START = {
    basic: make(T('Yeni tema'), 'flat', '#000000', '#0A0A0B', '#FFFFFF', '#2F3136', '#CFE6FF', '#2F62FF', 'none', 'modern', 3), sepia: make(T('Yeni tema'), 'retro', '#F4EAD5', '#EADCC0', '#2B1E14', '#2B1E14', '#B5542D', '#2F5E5C', 'dots', 'sepia'),
    light: make(T('Yeni tema'), 'retro', '#F6F4EF', '#FFFFFF', '#1D1A17', '#1D1A17', '#E4572E', '#1F5FAD', 'dots', 'light'), dark: make(T('Yeni tema'), 'retro', '#08090B', '#111317', '#F4F1EA', '#CFC9BC', '#B8C4F0', '#A9C7F5', 'dots', 'dark'),
    larp: make(T('Yeni tema'), 'retro', '#16060A', '#240A0F', '#EADBC2', '#8C6E3C', '#B8955A', '#C9A96A', 'none', 'larp'), witch: make(T('Yeni tema'), 'retro', '#160A2C', '#24123F', '#FFFDF6', '#B9A0F5', '#FFD84D', '#8D5CF0', 'stars', 'witch')
  };
  const mine = AL.myThemes;
  const keep = l => AL.store.set('mine', l.slice(0, 60));
  const same = (a, b) => JSON.stringify(a) === JSON.stringify(b);

  /** One of our own pictures as the 16 by 16 squares of the workshop. */
  function squares(name) {
    const { map } = AL.ICONS[name], w = map[0].length, x0 = Math.floor((16 - w) / 2), y0 = Math.floor((16 - map.length) / 2), to = { '#': 1, '+': 3, x: 2, y: 3, w: 3, g: 4 };
    return Array.from({ length: 256 }, (_, i) => { const c = (map[(i >> 4) - y0] || '')[(i & 15) - x0]; return c && c !== '.' ? to[c] || 1 : '.'; }).join('');
  }
  /** A small drawing of the app in these colours. */
  AL.themeCard = t => {
    const { v } = OWN.vars(t), flat = t.base === 'flat', r = flat ? Math.min(6, t.radius / 2) : 5, box = (x, y, w, h, f, more = '') => `<rect x="${x}" y="${y}" width="${w}" height="${h}" fill="${f}" ${more}/>`, edge = `stroke="${v['--line']}" stroke-width="${flat ? .7 : 1.6}"`;
    const cards = [[62, 44], [62, 74]].map(([x, y]) => `${flat ? '' : box(x + 2.5, y + 2.5, 126, 24, v['--sh'], `rx="${r}"`)}${box(x, y, 126, 24, v['--card'], `rx="${r}" ${edge}`)}${box(x + 9, y + 7, 46, 3.4, v['--text'])}${box(x + 9, y + 14, 66, 2.4, v['--muted'])}`).join('');
    const icon = /[1-4]/.test(t.icon) ? AL.pixelSVG(AL.ownIcon(t)).replace('<svg ', '<svg x="150" y="14" width="26" height="26" ') : '';
    return `<svg class="mini" viewBox="0 0 200 112" role="img" aria-label="${T`${esc(t.name)} önizlemesi`}">${box(0, 0, 200, 112, v['--bg'])}${box(0, 0, 48, 112, v['--card'])}${box(48, 0, flat ? .7 : 1.6, 112, v['--line'])}${[16, 28, 40, 52].map((y, i) => box(9, y, [28, 22, 30, 19][i], 3, i ? v['--muted'] : v['--accent'])).join('')}
      ${box(62, 20, 58, 7, v['--text'])}${cards}${box(156, 51, 22, 10, v['--accent'], `rx="${flat ? 1.5 : 5}"`)}${Array.from({ length: 11 }, (_, i) => box(156 + i * 2.1, 82, 1, 9, i < 7 ? v['--accent2'] || t.accent2 : v['--dash'])).join('')}${icon}</svg>`;
  };
  const pack = t => 'TIES1.' + btoa(String.fromCharCode(...new TextEncoder().encode(JSON.stringify(t)))), unpack = s => { try { return OWN.clean(JSON.parse(new TextDecoder().decode(Uint8Array.from(atob(s.trim().replace(/^TIES1\./, '')), c => c.charCodeAt(0))))); } catch (e) { return null; } };
  AL.themeCode = { pack, unpack };

  /** While the workshop is open the app wears the draft; leaving the page gives the chosen theme back. */
  let trying = false;
  const wear = t => { trying = true; LOOK.apply({ ...LOOK.now, style: 'own', own: t }); AL.$$('.mark').forEach(m => m.innerHTML = AL.mark(document.documentElement.dataset.theme)); };
  const undress = () => { if (!trying) return; trying = false; LOOK.apply(LOOK.now); AL.$$('.mark').forEach(m => m.innerHTML = AL.mark(document.documentElement.dataset.theme)); };
  addEventListener('hashchange', () => { if (!/^#themes\/(new|edit|tryon)/.test(location.hash)) undress(); });

  const card = (t, sub, buttons, id) => `<li data-card="${esc(id)}">${AL.themeCard(t)}<div class="cardtext"><h2>${esc(t.name)}</h2><p>${sub}</p></div><div class="bar">${buttons}</div></li>`;
  const B = (k, n, main) => `<button type="button" class="btn btn--sm${main ? ' btn--primary' : ''}" data-a="${k}">${n}</button>`;

  function list(main) {
    const all = mine(), worn = LOOK.now.style === 'own' ? LOOK.now.own : null;
    main.innerHTML = `<h1>${T`Temalar`}</h1><p class="intro">${T`Kendi temanı yap, uygulamanın her yeri ona dönsün. Beğenirsen toplulukla paylaş.`}</p>
      <div class="bar"><a class="btn btn--primary" href="#themes/new">${T`Yeni tema`}</a><button type="button" class="btn" id="bring">${T`Koddan ekle`}</button><a class="btn" href="#community">${T`Topluluktan seç`}</a></div><p class="msg" role="status"></p>
      ${all.length ? `<ul class="themes">${all.map(m => card(m.t, m.by ? T`Yapan: ${esc(m.by)}` : m.cloud ? T('Toplulukta paylaşıldı') : T('Sadece sende'), `${same(m.t, worn) ? `<span class="badge">${T`Kullanılıyor`}</span>` : B('use', T('Kullan'), true)}${B('edit', m.by ? T('Uyarla') : T('Düzenle'))}${m.by || m.cloud ? '' : B('share', T('Paylaş'))}${B('code', T('Kodu kopyala'))}${B('drop', T('Sil'))}`, m.id)).join('')}</ul>` : `<div class="card empty">${T`Henüz teman yok. Sıfırdan başlayabilir ya da topluluktan bir tane ekleyebilirsin.`}</div>`}`;
    const msg = t => { $('.msg', main).textContent = t; };
    $('.themes', main)?.addEventListener('click', async e => {
      const b = e.target.closest('[data-a]'); if (!b) return; const m = all.find(x => x.id === b.closest('[data-card]').dataset.card), k = b.dataset.a;
      if (k === 'use') { await AL.setLook({ style: 'own', own: m.t }, e); list(main); }
      if (k === 'edit') location.hash = '#themes/edit-' + m.id;
      if (k === 'code') AL.copy(pack(m.t), b);
      if (k === 'share') share(m).then(ok => { if (ok) { list(main); $('.msg', main).textContent = T('Paylaşıldı. Beğeniler geldikçe rozet kazanırsın.'); } });
      if (k === 'drop' && await AL.ask(T`${m.t.name} silinsin mi?`, m.cloud && !m.by ? T('Sadece bu bilgisayardan silinir. Topluluktan kaldırmak için Topluluk sekmesindeki Benimkiler bölümünü kullan.') : T('Bu bilgisayardan silinir.'), T('Sil'))) { keep(mine().filter(x => x.id !== m.id)); list(main); }
    });
    $('#bring', main).addEventListener('click', async () => {
      const { v, f } = await AL.choose(T('Koddan tema ekle'), `<label class="field"><span>${T`Tema kodu`}</span><textarea name="code" rows="4" placeholder="TIES1."></textarea></label>`, [['', T('Vazgeç')], ['yes', T('Ekle'), true]]); if (v !== 'yes') return;
      const t = unpack(String(f.code || '')); if (!t) return msg(T('Bu geçerli bir tema kodu değil.'));
      if (mine().some(m => same(m.t, t))) return msg(T('Bu tema zaten sende var.'));
      keep([{ id: newId(), t }, ...mine()]); list(main); $('.msg', main).textContent = T`${t.name} eklendi.`;
    });
  }
  const newId = () => crypto.randomUUID().slice(0, 8);

  /** Colours that go together: one hue for the room, one across from it for the light. */
  function surprise(t) {
    const R = (a, b) => a + Math.random() * (b - a), h = R(0, 360), dark = Math.random() < .7, h2 = (h + [150, 180, 210, 30, 300][Math.floor(R(0, 5))]) % 360;
    const hsl = (h, s, l) => { const a = s * Math.min(l, 1 - l), f = n => { const k = (n + h / 30) % 12; return Math.round(255 * (l - a * Math.max(-1, Math.min(k - 3, 9 - k, 1)))).toString(16).padStart(2, '0'); }; return `#${f(0)}${f(8)}${f(4)}`.toUpperCase(); };
    const any = l => l[Math.floor(R(0, l.length))][0];
    return OWN.clean({ ...t, bg: hsl(h, R(.2, .6), dark ? R(.02, .08) : R(.9, .96)), card: hsl(h, R(.2, .5), dark ? R(.09, .14) : R(.84, .99)), text: hsl(h, .3, dark ? .95 : .1), line: hsl(h, R(.15, .4), dark ? R(.3, .7) : R(.08, .3)), accent: hsl(h2, R(.65, .95), dark ? R(.6, .75) : R(.36, .46)), accent2: hsl((h2 + 40) % 360, R(.5, .9), dark ? R(.5, .65) : R(.3, .42)), pattern: any(PATTERN), base: any(BASE), radius: Math.round(R(0, 14)) });
  }

  function editor(main, from) {
    const old = from && mine().find(m => m.id === from), l = LOOK.now, first = { ...START[l.style === 'arcade' ? l.arcade : 'basic'] }; first.icon = squares(l.style === 'arcade' ? l.arcade : 'dark');
    let t = OWN.clean(old ? old.t : l.style === 'own' ? { ...l.own, name: T('Yeni tema') } : first), back = [], brush = '1';
    if (old && old.by) t.name = OWN.clean({ ...t, name: t.name.slice(0, 22) + ' 2' }).name;
    const pick = (k, label, opts) => `<div class="pick" role="group" aria-label="${label}">${opts.map(([v, n]) => `<button type="button" data-set="${k}" data-v="${v}">${n}</button>`).join('')}</div>`, row = (n, c, id = '') => `<li${id}><div><h3>${n}</h3></div>${c}</li>`;
    main.innerHTML = `<h1>${old && !old.by ? T('Temayı düzenle') : T('Yeni tema')}</h1><p class="intro">${T`Değiştirdiğin her şey hemen bu pencerede görünür. Kaydetmeden çıkarsan eski teman geri gelir.`}</p>
      <div class="shop"><div>
        <ul class="card rows">${row(T('Adı'), `<input type="text" id="tn" maxlength="24" aria-label="${T`Temanın adı`}">`)}${row(T('Yapı'), pick('base', T('Yapı'), BASE))}
          <li class="wide"><div><h3>${T`Renkler`}</h3></div><div class="inks">${OWN.COLORS.map(k => `<label><input type="color" data-ink="${k}"><span>${LETTERS[k]}</span></label>`).join('')}</div><p id="eye" role="status"></p></li>
          ${row(T('Zemin deseni'), pick('pattern', T('Zemin deseni'), PATTERN))}${row(T('Düğme sesi'), pick('sound', T('Düğme sesi'), SOUND))}${row(T('Köşe yuvarlaklığı'), `<div class="range-row"><input type="range" id="tr" min="0" max="20" aria-label="${T`Köşe yuvarlaklığı`}"><output></output></div>`, ' id="round"')}</ul>
      </div><aside><h2>${T`Simge`}</h2><p class="muted">${T`Tema seçilince ekranın ortasında belirir.`}</p><canvas id="px" width="320" height="320" tabindex="0" role="application" aria-label="${T`16'ya 16 simge. Ok tuşlarıyla gez, boşlukla boya, 1 ile 4 arası renk seçer, 0 siler.`}"></canvas>
        <div class="brushes" role="group" aria-label="${T`Fırça rengi`}">${['1', '2', '3', '4', '.'].map((c, i) => `<button type="button" data-brush="${c}" aria-label="${[T('Vurgu'), T('İkinci vurgu'), T('Yazı'), T('Çizgi'), T('Silgi')][i]}" title="${[T('Vurgu'), T('İkinci vurgu'), T('Yazı'), T('Çizgi'), T('Silgi')][i]}"></button>`).join('')}</div>
        <div class="bar"><select id="ready" aria-label="${T`Hazır simge`}"><option value="">${T`Hazır simge`}</option>${[['sepia', T('Kum saati')], ['light', T('Güneş')], ['dark', T('Ay')], ['larp', T('Kuru kafa')], ['witch', T('Şapka')]].map(([v, n]) => `<option value="${v}">${n}</option>`).join('')}</select><button type="button" class="btn btn--sm" id="wipe">${T`Temizle`}</button></div></aside></div>
      <div class="bar shopbar"><button type="button" class="btn btn--primary" id="save">${T`Kaydet ve kullan`}</button><button type="button" class="btn" id="luck">${T`Şaşırt beni`}</button><button type="button" class="btn" id="undo">${T`Geri al`}</button><a class="btn" href="#themes">${T`Vazgeç`}</a></div>`;
    const cv = $('#px', main), g = cv.getContext('2d'); let cur = [7, 7], down = false, keys = false;
    const inks = () => { const { v } = OWN.vars(t); return { 1: t.accent, 2: t.accent2, 3: v['--text'], 4: t.line }; };
    function pixels() {
      const c = inks(), { v } = OWN.vars(t); g.fillStyle = t.bg; g.fillRect(0, 0, 320, 320);
      for (let i = 0; i < 256; i++) { const x = (i & 15) * 20, y = (i >> 4) * 20; if (t.icon[i] !== '.') { g.fillStyle = c[t.icon[i]]; g.fillRect(x, y, 20, 20); } g.strokeStyle = v['--pat']; g.strokeRect(x + .5, y + .5, 20, 20); }
      if (keys) { g.strokeStyle = v['--text']; g.lineWidth = 2; g.strokeRect(cur[0] * 20 + 1, cur[1] * 20 + 1, 18, 18); g.lineWidth = 1; }
      $$('[data-brush]', main).forEach(b => { b.style.background = b.dataset.brush === '.' ? 'none' : c[b.dataset.brush]; b.setAttribute('aria-pressed', b.dataset.brush === brush); });
    }
    function show() {
      wear(t); const n = $('#tn', main); if (n !== document.activeElement) n.value = t.name;
      OWN.COLORS.forEach(k => { $(`[data-ink=${k}]`, main).value = t[k].toLowerCase(); }); $$('[data-set]', main).forEach(b => b.setAttribute('aria-pressed', t[b.dataset.set] === b.dataset.v));
      $('#round', main).hidden = t.base !== 'flat'; $('#tr', main).value = t.radius; $('#tr', main).nextElementSibling.textContent = t.radius + ' px'; $('#undo', main).disabled = !back.length;
      const r = Math.min(OWN.ratio(t.text, t.bg), OWN.ratio(t.text, t.card)), a = OWN.ratio(t.accent, t.bg);
      $('#eye', main).textContent = r < 4.5 ? T('Yazı rengi zeminde zor okunuyor, okunacak kadar kendiliğinden düzeltiyorum.') : a < 2 ? T('Vurgu rengi zemine çok yakın, açık düğmeler zor seçilir.') : T('Yazılar rahat okunuyor.');
      pixels();
    }
    const step = () => { back.push(t); if (back.length > 60) back.shift(); }, set = (patch, quiet) => { const n = OWN.clean({ ...t, ...patch }); if (same(n, t)) return; if (!quiet) step(); t = n; show(); };
    const paint = (x, y) => { if (x < 0 || y < 0 || x > 15 || y > 15) return; const i = y * 16 + x; if (t.icon[i] !== brush) { t = { ...t, icon: t.icon.slice(0, i) + brush + t.icon.slice(i + 1) }; pixels(); } };
    const spot = e => { const r = cv.getBoundingClientRect(); return [Math.floor(16 * (e.clientX - r.left) / r.width), Math.floor(16 * (e.clientY - r.top) / r.height)]; };
    cv.addEventListener('pointerdown', e => { down = true; keys = false; step(); try { cv.setPointerCapture(e.pointerId); } catch (x) {} cur = spot(e); paint(...cur); $('#undo', main).disabled = false; });
    cv.addEventListener('pointermove', e => { if (!down) return; const [x, y] = spot(e), n = Math.max(Math.abs(x - cur[0]), Math.abs(y - cur[1]), 1); for (let i = 1; i <= n; i++) paint(Math.round(cur[0] + (x - cur[0]) * i / n), Math.round(cur[1] + (y - cur[1]) * i / n)); cur = [x, y]; });
    ['pointerup', 'pointercancel'].forEach(k => cv.addEventListener(k, () => { down = false; }));
    cv.addEventListener('keydown', e => {
      const m = { ArrowLeft: [-1, 0], ArrowRight: [1, 0], ArrowUp: [0, -1], ArrowDown: [0, 1] }[e.key]; keys = true;
      if (m) cur = cur.map((v, i) => AL.clamp(v + m[i], 0, 15)); else if (/^[1-4]$/.test(e.key)) brush = e.key; else if (e.key === '0') brush = '.'; else if (e.key === ' ' || e.key === 'Enter') { step(); paint(...cur); } else return;
      e.preventDefault(); pixels();
    });
    cv.addEventListener('blur', () => { keys = false; pixels(); });
    main.addEventListener('click', e => { const b = e.target.closest('[data-set],[data-brush]'); if (!b) return; if (b.dataset.brush) { brush = b.dataset.brush; pixels(); } else { set({ [b.dataset.set]: b.dataset.v }); if (b.dataset.set === 'sound') AL.sound('ok', true); } });
    // Dragging inside the colour window is one step, not a hundred.
    $$('[data-ink]', main).forEach(i => { let open = false; i.addEventListener('input', () => { if (!open) { step(); open = true; } set({ [i.dataset.ink]: i.value }, true); }); i.addEventListener('change', () => { open = false; }); });
    $('#tn', main).addEventListener('input', e => { t = { ...t, name: e.target.value }; });
    $('#tr', main).addEventListener('input', e => set({ radius: +e.target.value }, true));
    $('#ready', main).addEventListener('change', e => { if (e.target.value) set({ icon: squares(e.target.value) }); e.target.value = ''; });
    $('#wipe', main).addEventListener('click', () => set({ icon: '.'.repeat(256) })); $('#luck', main).addEventListener('click', () => { step(); t = surprise(t); show(); }); $('#undo', main).addEventListener('click', () => { if (back.length) { const n = $('#tn', main).value; t = { ...back.pop(), name: n }; show(); } });
    $('#save', main).addEventListener('click', async e => {
      t = OWN.clean(t); const all = mine(), at = old && !old.by ? all.findIndex(m => m.id === old.id) : -1, fresh = at < 0;
      if (fresh) all.unshift({ id: newId(), t }); else all[at] = { id: old.id, t, cloud: same(all[at].t, t) ? all[at].cloud : null }; // a changed theme is a new one for the community
      keep(all); trying = false; await AL.setLook({ style: 'own', own: t }, e); LOOK.apply(LOOK.now); if (fresh) AL.invoke('theme_made').catch(() => {}); location.hash = '#themes';
    });
    show();
  }

  // ---------- community ----------
  /** Drawn by us, so the page has something to pick from on its first day. Never mixed with what people share. */
  const art = rows => { const w = Math.max(...rows.map(r => r.length)), x = (16 - w) >> 1, y = (16 - rows.length) >> 1; return Array.from({ length: 256 }, (_, i) => (rows[(i >> 4) - y] || '')[(i & 15) - x] || '.').join(''); };
  const OURS = [
    { ...make(T('Gece Vardiyası'), 'flat', '#07090F', '#0E131F', '#EAF0FF', '#2B3850', '#FFB454', '#4F7CFF', 'lines', 'modern', 6), icon: art(['....1111....', '..11111111..', '.1111111111.', '.1133113311.', '.1132113211.', '111111111111', '111111111111', '111111111111', '111111111111', '11.111.11.11', '1...1...1..1']) },
    { ...make(T('Vişne Kola'), 'retro', '#1B070B', '#2B0D14', '#FFE9E4', '#C8637A', '#FF4D6D', '#FFC2A1', 'dots', 'larp'), icon: art(['.......22.', '......2.2.', '.....2..2.', '....2...2.', '...2....2.', '.111...111', '13111.1311', '11111.1111', '11111.1111', '.111...11.']) },
    { ...make(T('Orman Kampı'), 'retro', '#F0F1E2', '#DDE3C6', '#1F2A1C', '#1F2A1C', '#C4541C', '#2E6B3F', 'grid', 'sepia'), icon: art(['......2......', '.....222.....', '....22222....', '...2222222...', '.....222.....', '....22222....', '...2222222...', '..222222222..', '....22222....', '..222222222..', '.22222222222.', '......4......', '......4......']) },
    { ...make(T('Buz Pateni'), 'flat', '#F4FAFF', '#FFFFFF', '#0B1B2B', '#A9C3DA', '#0067C5', '#00A3B4', 'slant', 'light', 12), icon: art(['.....1.....', '..1..1..1..', '...1.1.1...', '.1..111..1.', '..1.111.1..', '11111311111', '..1.111.1..', '.1..111..1.', '...1.1.1...', '..1..1..1..', '.....1.....']) },
    { ...make(T('Yıldırım'), 'flat', '#000000', '#0D0D05', '#FFFFFF', '#3B3A17', '#F6E700', '#FF7A00', 'none', 'dark', 0), icon: art(['....1111', '...1111.', '..1111..', '.1111...', '1111111.', '..1111..', '..111...', '.111....', '.11.....', '11......', '1.......']) },
    { ...make(T('Mürekkep Kedi'), 'retro', '#F6F1EA', '#FFFFFF', '#1A1523', '#1A1523', '#6B3FA0', '#D9547E', 'stars', 'witch'), icon: art(['44.......44', '4244...4424', '42244444224', '44444444444', '44114441144', '44114441144', '44444244444', '44442224444', '.444444444.', '..4444444..']) }
  ].map(OWN.clean);
  const HEART = '<svg viewBox="0 0 16 16" aria-hidden="true"><path d="M2 5h2V3h3v2h2V3h3v2h2v4h-2v2h-2v2H9v1H7v-1H6v-2H4V9H2z"/></svg>';
  async function share(m) {
    const p = await AL.invoke('get_prefs');
    const { v, f } = await AL.choose(T`${m.t.name} paylaşılsın mı?`, `${AL.themeCard(m.t)}<label class="field"><span>${T`Görünecek takma adın`}</span><input type="text" name="nick" maxlength="24" value="${esc(p.nick || '')}" placeholder="${T`Anonim`}"></label><p class="muted">${T`Tema, adı ve takma adın herkese açık olur. Gerçek adını yazma. Hesap açılmaz, bilgisayarın rastgele bir anahtarla tanınır. İstediğin zaman kaldırabilirsin.`}</p>`, [['', T('Vazgeç')], ['yes', T('Paylaş'), true]]);
    if (v !== 'yes') return false;
    const nick = String(f.nick || '').trim();
    try {
      if (nick !== p.nick) await AL.setPrefs({ nick }); const r = await AL.invoke('cloud_share', { theme: m.t, nick });
      keep(mine().map(x => x.id === m.id ? { ...x, cloud: r.id } : x)); AL.store.set('shared', true); return true;
    } catch (e) { await AL.choose(T('Paylaşılamadı'), `<p>${esc(e)}</p>`, [['', T('Tamam'), true]]); return false; }
  }
  let view = { sort: 'top', q: '' };
  async function community(main) {
    main.innerHTML = `<h1>${T`Topluluk`}</h1><p class="intro">${T`Başkalarının yaptığı temaları gez, beğen, tek tuşla kullan. En çok beğenilen en üstte durur.`}</p><div class="bar hunt"><div class="pick" role="group" aria-label="${T`Sıralama`}">${[['top', T('En beğenilen')], ['new', T('En yeni')], ['mine', T('Benimkiler')]].map(([v, n]) => `<button type="button" data-sort="${v}">${n}</button>`).join('')}</div><input type="search" id="tq" placeholder="${T`Tema ya da kişi ara`}" aria-label="${T`Tema ya da kişi ara`}" maxlength="24" value="${esc(view.q)}"></div><p class="msg" role="status"></p><ul class="themes" id="tl"></ul><div class="bar"><button type="button" class="btn" id="more" hidden>${T`Daha fazla`}</button></div><section class="ours"><h2>${T`Bizden`}</h2><p class="muted">${T`Ties Tweaker ile gelen hazır temalar.`}</p><ul class="themes" id="ours"></ul></section>`;
    const ours = () => { const have = mine(), worn = LOOK.now.style === 'own' ? LOOK.now.own : null; $('#ours', main).innerHTML = OURS.map((t, i) => card(t, T('Yapan: Ties Tweaker'), `${same(t, worn) ? `<span class="badge">${T`Kullanılıyor`}</span>` : B('wear', have.some(m => same(m.t, t)) ? T('Kullan') : T('Ekle ve kullan'), true)}${B('remix', T('Uyarla'))}`, 'o' + i)).join(''); };
    ours();
    $('#ours', main).addEventListener('click', async e => {
      const b = e.target.closest('[data-a]'); if (!b) return; const t = OURS[+b.closest('[data-card]').dataset.card.slice(1)]; let m = mine().find(x => same(x.t, t));
      if (!m) { m = { id: newId(), t, cloud: null, by: 'Ties Tweaker' }; keep([m, ...mine()]); }
      if (b.dataset.a === 'remix') { location.hash = '#themes/edit-' + m.id; return; }
      await AL.setLook({ style: 'own', own: t }, e); ours();
    });
    const ul = $('#tl', main), msg = (t, bad) => { const m = $('.msg', main); m.textContent = t; m.classList.toggle('msg--bad', !!bad); }; let items = [], page = 0, turn = 0;
    if (!await AL.invoke('cloud_ready')) { $(".hunt", main).remove(); $('.msg', main).remove(); ul.outerHTML = `<div class="card empty shut"><p>${T`Paylaşım henüz açılmadı. Açılınca herkesin temaları burada sıralanacak. O zamana kadar kendi temanı kodla arkadaşına yollayabilirsin.`}</p><a class="btn btn--primary" href="#themes/new">${T`Tema yap`}</a></div>`; return; }
    const draw = () => {
      const have = mine();
      ul.innerHTML = items.map(i => { const got = have.some(m => m.cloud === i.id || same(m.t, i.theme)); return card(i.theme, T`Yapan: ${esc(i.by || T('Anonim'))}`, `<button type="button" class="btn btn--sm like" data-a="like" aria-pressed="${i.liked}" aria-label="${T`Beğen, ${i.likes} beğeni`}"${i.mine ? ' disabled' : ''}>${HEART}${AL.num(i.likes)}</button>${got ? B('use', T('Kullan'), true) : B('add', T('Ekle ve kullan'), true)}${i.mine ? B('drop', T('Kaldır')) : B('report', T('Bildir'))}`, i.id); }).join('');
    };
    async function load(more) {
      const my = ++turn; page = more ? page + 1 : 0; $$('[data-sort]', main).forEach(b => b.setAttribute('aria-pressed', b.dataset.sort === view.sort)); if (!more) msg(T('Yükleniyor…'));
      try {
        const r = await AL.invoke('cloud_list', { sort: view.sort, q: view.q, page }); if (my !== turn) return;
        const got = r.themes.map(x => ({ ...x, theme: OWN.clean(x.theme) })).filter(x => x.theme && Number.isInteger(x.id) && !(more && items.some(y => y.id === x.id))); items = more ? [...items, ...got] : got;
        draw(); $('#more', main).hidden = !r.more; msg(items.length ? '' : view.q ? T('Buna uyan tema yok.') : view.sort === 'mine' ? T('Henüz tema paylaşmadın.') : T('Henüz tema yok. İlk paylaşan sen ol.'));
      } catch (e) { if (my !== turn) return; if (more) page--; msg(String(e), true); }
    }
    ul.addEventListener('click', async e => {
      const b = e.target.closest('[data-a]'); if (!b) return; const i = items.find(x => x.id === +b.closest('[data-card]').dataset.card), k = b.dataset.a;
      try {
        if (k === 'like') { b.disabled = true; const r = await AL.invoke('cloud_like', { id: i.id, on: !i.liked }); i.liked = r.liked; i.likes = r.likes; draw(); $(`[data-card="${i.id}"] .like`, ul)?.focus(); }
        if (k === 'add') keep([{ id: newId(), t: i.theme, cloud: i.id, by: i.mine ? null : i.by || T('Anonim') }, ...mine()]);
        if (k === 'add' || k === 'use') { await AL.setLook({ style: 'own', own: i.theme }, e); draw(); }
        if (k === 'drop' && await AL.ask(T`${i.theme.name} topluluktan kaldırılsın mı?`, T('Beğenileri de silinir. Sendeki kopyası durur.'), T('Kaldır'))) { await AL.invoke('cloud_drop', { id: i.id }); keep(mine().map(m => m.cloud === i.id && !m.by ? { ...m, cloud: null } : m)); load(); }
        if (k === 'report' && await AL.ask(T('Bu temayı bildir'), T('Adı ya da simgesi rahatsız edici mi? Birkaç kişi bildirirse tema gizlenir ve incelenir.'), T('Bildir'))) { await AL.invoke('cloud_report', { id: i.id }); msg(T('Bildirildi, teşekkürler.')); }
      } catch (x) { b.disabled = false; msg(String(x), true); }
    });
    $$('[data-sort]', main).forEach(b => b.addEventListener('click', () => { view.sort = b.dataset.sort; load(); })); let wait;
    $('#tq', main).addEventListener('input', e => { clearTimeout(wait); wait = setTimeout(() => { view.q = e.target.value.trim(); load(); }, 350); }); $('#more', main).addEventListener('click', () => load(true));
    load(); if (AL.store.get('shared')) AL.invoke('cloud_me').catch(() => {});
  }
  AL.pages.themes = async (main, arg = '') => { undress(); arg === 'new' ? editor(main) : arg.startsWith('edit-') ? editor(main, arg.slice(5)) : list(main); };
  AL.pages.community = async main => { undress(); await community(main); };
  document.addEventListener('click', e => { const b = e.target.closest('[data-mine]'); if (b) { const m = mine().find(x => x.id === b.dataset.mine); if (m) AL.setLook({ style: 'own', own: m.t }, e); } });
  if (AL.store.get('shared')) setTimeout(() => AL.invoke('cloud_me').catch(() => {}), 20000); // likes that came while the app was closed
})();
