/* Seans Fişi, drawn twice from the same list of lines: as a page (readable, selectable) and as a picture to share. */
(function () {
  const { esc, num } = AL;
  AL.long = s => { const m = Math.round(s / 60); return m >= 60 ? T`${Math.floor(m / 60)} sa ${m % 60} dk` : m ? T`${m} dk` : T`${Math.round(s)} sn`; };
  const clock = t => new Date(t).toLocaleTimeString(LANG.locale, { hour: '2-digit', minute: '2-digit' });
  const day = t => new Date(t).toLocaleDateString(LANG.locale, { day: 'numeric', month: 'long', year: 'numeric' });
  const plain = n => n.replace(/\.exe$/i, '');

  /** all: every session, for the running totals. */
  AL.slip = (s, all = [], alarm = null) => {
    const f = s.fps, mine = all.filter(x => x.game === s.game && x.at <= s.at), week = mine.filter(x => x.at > s.at - 7 * 864e5).reduce((n, x) => n + x.seconds, 0);
    const ram = [...s.hogs].sort((a, b) => b.mb - a.mb)[0], cpu = [...s.hogs].sort((a, b) => b.cpu - a.cpu)[0];
    const rows = [[T('Süre'), AL.long(s.seconds)]];
    if (f) rows.push([T('Ortalama FPS'), num(f.avg)], [T('En kötü %1'), num(f.low1)], [T('Dakikada takılma'), num(f.stutters, 1)]);
    if (s.tempMax != null) rows.push([T('Ekran kartı, en sıcak'), `${num(s.tempMax)} °C`]);
    if (s.ramPeak) rows.push([T('RAM, en dolu'), T`%${s.ramPeak}`]);
    const side = [];
    if (ram) side.push([plain(ram.name), AL.mb(ram.mb), T('En çok RAM')]);
    if (cpu && cpu.cpu >= 1) side.push([plain(cpu.name), T`%${num(cpu.cpu)}`, T('En çok işlemci')]);
    const note = alarm ? (alarm.percent <= -1 && alarm.percent <= alarm.lowPercent / 1.5 ? T`Normalden %${num(-alarm.percent)} yavaş` : T`En kötü %1 normalden %${num(-alarm.lowPercent)} düşük`) : '';
    return {
      no: s.id, name: s.name, when: `${day(s.at)}, ${clock(s.at)} - ${s.cut ? '?' : clock(s.at + s.seconds * 1000)}`, rows, side, note, graph: f ? f.graph : [],
      foot: [mine.length > 1 ? T`Bu oyunda ${mine.length}. seans, son 7 günde ${AL.long(week)}` : T('Bu oyunda ilk seans'), s.cut ? T('Ties Tweaker oyundan önce kapandığı için sonu eksik') : ''].filter(Boolean)
    };
  };

  /** One line per piece of the session, tall = many frames. In the retro themes it doubles as the bar code. */
  const LINES = 72;
  function bars(graph) {
    if (!graph.length) return [];
    const n = Math.min(LINES, Math.max(24, graph.length)), top = Math.max(...graph) || 1;
    return Array.from({ length: n }, (_, i) => { const a = Math.floor(i * graph.length / n), b = Math.max(a + 1, Math.floor((i + 1) * graph.length / n)); return Math.min(...graph.slice(a, b)) / top; });
  }

  AL.slipHTML = m => `<article class="slip" aria-label="${T`Seans fişi ${m.no}`}"><header><span class="mark" aria-hidden="true">${AL.mark(document.documentElement.dataset.theme)}</span><b>Ties Tweaker</b><span>${T`Fiş ${m.no}`}</span></header>
    <h2>${esc(m.name)}</h2><p class="when">${m.when}</p>
    ${m.note ? `<p class="slow">${m.note}</p>` : ''}
    <dl>${m.rows.map(([k, v]) => `<div><dt>${k}</dt><dd>${v}</dd></div>`).join('')}</dl>
    ${m.side.length ? `<dl class="side">${m.side.map(([n, v, what]) => `<div><dt>${what}<small>${esc(n)}</small></dt><dd>${v}</dd></div>`).join('')}</dl>` : ''}
    ${m.graph.length ? `<figure><div class="fbars" role="img" aria-label="${T`Seans boyunca FPS, en çok ${num(Math.max(...m.graph))}`}">${bars(m.graph).map(h => `<i style="--h:${(h * 100).toFixed(1)}%"></i>`).join('')}</div><figcaption>${T`Baştan sona FPS, en çok ${num(Math.max(...m.graph))}`}</figcaption></figure>` : ''}
    <footer>${m.foot.map(f => `<p>${f}</p>`).join('')}</footer></article>`;

  /** The same receipt as a PNG, in the colours of the theme on screen. */
  AL.slipPNG = async m => {
    const root = getComputedStyle(document.documentElement), v = n => root.getPropertyValue(n).trim(), basic = document.documentElement.dataset.theme === 'modern';
    // A canvas cannot look inside nested variables, so the page works the font out for us.
    const probe = document.createElement('span'); probe.style.font = '16px var(--f-ui)'; document.body.append(probe); const ui = getComputedStyle(probe).fontFamily; probe.style.fontFamily = 'var(--f-display)'; const big = getComputedStyle(probe).fontFamily; probe.style.fontFamily = 'var(--f-label)'; const label = getComputedStyle(probe).fontFamily; probe.remove();
    const W = 720, P = 56, c = document.createElement('canvas'), g = c.getContext('2d'), font = (size, w = 400, fam = ui) => `${w} ${size}px ${fam}`, digits = (size, w = 400) => basic ? font(size, w) : font(Math.round(size * .86), 400, label);
    await Promise.all([font(28), font(28, 600), font(60, 600, big), digits(28)].map(f => document.fonts.load(f, T('AaĞğİış')).catch(() => {})));
    const wrap = (text, f, width) => { g.font = f; const out = ['']; for (const w of text.split(' ')) { const t = (out[out.length - 1] + ' ' + w).trim(); if (g.measureText(t).width > width && out[out.length - 1]) out.push(w); else out[out.length - 1] = t; } return out; };
    const fit = (text, f, width) => { g.font = f; if (g.measureText(text).width <= width) return text; let t = text; while (t && g.measureText(t + '…').width > width) t = t.slice(0, -1); return t + '…'; };
    const title = wrap(m.name, font(basic ? 48 : 60, basic ? 600 : 400, big), W - 2 * P).slice(0, 3), foot = m.foot.flatMap(f => wrap(basic ? f : f.toLocaleUpperCase(LANG.code), digits(22), W - 2 * P));
    const ink = v('--text'), soft = v('--soft'), dash = v('--dash'), edge = 14, lh = basic ? 56 : 62;
    const H = Math.round(edge * 2 + 134 + title.length * lh + 62 + (m.note ? 76 : 0) + m.rows.length * 54 + 40 + (m.side.length ? m.side.length * 74 + 34 : 0) + (m.graph.length ? 190 : 0) + foot.length * 32 + 56);
    const M = 32; c.width = W + 2 * M; c.height = H + 2 * M;
    g.fillStyle = basic ? v('--bg') : v('--dash'); g.fillRect(0, 0, c.width, c.height);
    g.translate(M, M);
    const paper = () => { g.beginPath(); if (basic) return g.rect(0, 0, W, H); g.moveTo(0, edge); for (let x = 0; x < W; x += 24) { g.lineTo(x + 12, 0); g.lineTo(x + 24, edge); } g.lineTo(W, H - edge); for (let x = W; x > 0; x -= 24) { g.lineTo(x - 12, H); g.lineTo(x - 24, H - edge); } g.closePath(); };
    if (!basic) { g.save(); g.translate(8, 8); paper(); g.fillStyle = v('--sh'); g.fill(); g.restore(); }
    paper(); g.fillStyle = v('--card'); g.fill(); g.strokeStyle = v('--line'); g.lineWidth = basic ? 1.5 : 3; g.stroke();
    g.textBaseline = 'alphabetic';
    let y = edge + 72;
    const mark = new Image(); mark.src = 'data:image/svg+xml,' + encodeURIComponent(AL.mark(document.documentElement.dataset.theme).replace('<svg ', '<svg xmlns="http://www.w3.org/2000/svg" width="96" height="77" ').replace('width="96" height="77" viewBox', 'width="96" height="77" viewBox').replaceAll('currentColor', ink).replace(/xmlns="[^"]*"(.*)xmlns="[^"]*"/, 'xmlns="http://www.w3.org/2000/svg"$1'));
    try { await mark.decode(); const k = Math.min(48 / mark.width, 44 / mark.height); g.imageSmoothingEnabled = basic; g.drawImage(mark, P, y - 34, mark.width * k, mark.height * k); } catch (e) {}
    const up = (t, f) => !basic && f.includes(label) ? String(t).toLocaleUpperCase(LANG.code) : t; // that font has no small ş or ı
    const text = (t, x, f, color, right) => { t = up(t, f); g.font = f; g.fillStyle = color; g.textAlign = right ? 'right' : 'left'; g.fillText(t, x, y); };
    const rule = () => { g.strokeStyle = dash; g.lineWidth = basic ? 1.5 : 3; g.setLineDash(basic ? [] : [10, 8]); g.beginPath(); g.moveTo(P, y); g.lineTo(W - P, y); g.stroke(); g.setLineDash([]); };
    text('Ties Tweaker', P + 62, font(28, 600), ink); text(T`Fiş ${m.no}`, W - P, digits(24), soft, true);
    y += 34; rule(); y += lh + 6;
    for (const t of title) { text(t, P, font(basic ? 48 : 60, basic ? 600 : 400, big), ink); y += lh; }
    y -= 14; text(m.when, P, digits(24), soft); y += 46;
    if (m.note) { g.fillStyle = v('--bad'); g.fillRect(P, y - 12, basic ? 4 : 8, 44); y += 20; text(m.note, P + 24, digits(28, 600), v('--bad')); y += 56; }
    rule(); y += 48;
    for (const [k, val] of m.rows) { text(k, P, font(26), soft); text(val, W - P, digits(30, 600), ink, true); y += 54; }
    y -= 26;
    if (m.side.length) { rule(); y += 46; for (const [n, val, what] of m.side) { text(what, P, font(26), soft); text(val, W - P, digits(30, 600), ink, true); y += 30; text(fit(n, font(22), 420), P, font(22), v('--muted')); y += 44; } y -= 12; }
    if (m.graph.length) {
      rule(); y += 24; const b = bars(m.graph), w = (W - 2 * P) / b.length, h = 100, paint = g.createLinearGradient(P, 0, W - P, 0);
      paint.addColorStop(0, basic ? v('--a2') : ink); paint.addColorStop(1, basic ? v('--a1') : ink); g.fillStyle = paint;
      b.forEach((x, i) => g.fillRect(P + i * w, y + h * (1 - x), basic ? Math.max(2, w * .4) : w * .62, h * x));
      y += h + 34; text(T`Baştan sona FPS, en çok ${num(Math.max(...m.graph))}`, P, digits(22), v('--muted')); y += 26;
    }
    rule(); y += 42; for (const f of foot) { text(f, P, digits(22), v('--muted')); y += 32; }
    return new Promise((ok, no) => c.toBlob(b => b ? ok(b) : no(new Error(T('Resim çizilemedi'))), 'image/png'));
  };
  AL.slipSave = async (m, show) => AL.invoke('receipt_save', { id: m.no, png: [...new Uint8Array(await (await AL.slipPNG(m)).arrayBuffer())], show });
})();
