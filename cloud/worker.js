// Ties Tweaker community: themes, likes, reports. Runs on Cloudflare Workers with a D1 database (binding DB) and one secret (SALT).
// No accounts. A device makes a random key for itself; only the key's hash is stored, and it is what "my theme" and "my like" hang on.
const PAGE = 24, NET_LIKES = 5, HIDE_AT = 4, BODY = 2000;
const HEX = /^#[0-9A-F]{6}$/, COLORS = ['bg', 'card', 'text', 'line', 'accent', 'accent2'];
const LISTS = { base: ['flat', 'retro'], pattern: ['none', 'dots', 'grid', 'lines', 'slant', 'stars'], sound: ['modern', 'sepia', 'light', 'dark', 'larp', 'witch'] };
class No extends Error { constructor(status, text) { super(text); this.status = status; } }
const json = (v, status = 200) => new Response(JSON.stringify(v), { status, headers: { 'content-type': 'application/json; charset=utf-8', 'cache-control': 'no-store', 'x-content-type-options': 'nosniff' } });
const hash = async s => [...new Uint8Array(await crypto.subtle.digest('SHA-256', new TextEncoder().encode(s)))].map(b => b.toString(16).padStart(2, '0')).join('');

const words = v => String(v ?? '').normalize('NFC').replace(/[\p{C}<>]/gu, '').replace(/\s+/g, ' ').trim().slice(0, 24);
/** Lower case, Turkish letters and look-alike digits made plain, so "S1KT1R" is seen too. */
const plain = s => s.toLocaleLowerCase('tr').normalize('NFD').replace(/\p{M}/gu, '').replace(/ı/g, 'i').replace(/[013457@$!]/g, c => ({ 0: 'o', 1: 'i', 3: 'e', 4: 'a', 5: 's', 7: 't', '@': 'a', $: 's', '!': 'i' }[c]));
// Whole words, or parts that never sit inside an innocent word. Reports catch the rest.
const PARTS = ['orospu', 'siktir', 'sikerim', 'sikeyim', 'amcik', 'yarrak', 'yarak', 'kahpe', 'gavat', 'pezevenk', 'ibne', 'gotveren', 'fuck', 'nigger', 'nigga', 'faggot', 'whore', 'hitler', 'porno'], WHOLE = ['sik', 'amk', 'aq', 'oc', 'pic', 'got', 'cunt', 'nazi', 'rape', 'slut', 'bitch', 'porn', 'dick'];
const rude = s => { const p = plain(s), tight = p.replace(/[^a-z]/g, ''); return PARTS.some(w => tight.includes(w)) || p.split(/[^a-z]+/).some(w => WHOLE.includes(w)); };

/** Rebuilds the theme from what is allowed. Whatever else was sent is dropped. */
function theme(raw) {
  if (!raw || typeof raw !== 'object' || raw.v !== 1) throw new No(400, 'Bu geçerli bir tema değil');
  const t = { v: 1, name: words(raw.name) };
  if (!t.name) throw new No(400, 'Temaya bir ad ver');
  for (const k of COLORS) { const c = String(raw[k]).toUpperCase(); if (!HEX.test(c)) throw new No(400, 'Bu geçerli bir tema değil'); t[k] = c; }
  for (const k in LISTS) { if (!LISTS[k].includes(raw[k])) throw new No(400, 'Bu geçerli bir tema değil'); t[k] = raw[k]; }
  if (!Number.isInteger(raw.radius) || raw.radius < 0 || raw.radius > 20 || !/^[.1-4]{256}$/.test(raw.icon)) throw new No(400, 'Bu geçerli bir tema değil');
  t.radius = raw.radius; t.icon = raw.icon;
  return t;
}
const lum = h => { const [r, g, b] = [1, 3, 5].map(i => parseInt(h.slice(i, i + 2), 16) / 255).map(v => v <= .04045 ? v / 12.92 : ((v + .055) / 1.055) ** 2.4); return .2126 * r + .7152 * g + .0722 * b; };

export default {
  async fetch(req, env, ctx) {
    try { return await answer(req, env, ctx); }
    catch (e) { if (e instanceof No) return json({ error: e.message }, e.status); console.error(e && e.stack || e); return json({ error: 'Topluluk sunucusu şu an cevap veremiyor' }, 500); }
  }
};

async function answer(req, env, ctx) {
  const url = new URL(req.url), now = Math.floor(Date.now() / 1000), db = env.DB;
  const [v, what, idText, act, more] = url.pathname.split('/').filter(Boolean);
  if (v !== 'v1' || more) throw new No(404, 'Böyle bir şey yok');
  if (!env.SALT || env.SALT.length < 16) throw new Error('SALT is missing');
  const key = (req.headers.get('authorization') || '').replace(/^Bearer /, ''), who = /^[0-9a-f]{64}$/.test(key) ? await hash('who' + key) : null;
  const net = (await hash(env.SALT + (req.headers.get('cf-connecting-ip') || 'local'))).slice(0, 16);
  const me = () => { if (!who) throw new No(401, 'Anahtar eksik'); return who; };
  /** At most `max` times in `span` seconds; both the device and its address are counted, since a new key costs nothing. */
  async function limit(name, max, span) {
    const until = now + span, one = k => db.prepare('INSERT INTO hits (k, n, until) VALUES (?1, 1, ?2) ON CONFLICT (k) DO UPDATE SET n = CASE WHEN until <= ?3 THEN 1 ELSE n + 1 END, until = CASE WHEN until <= ?3 THEN ?2 ELSE until END RETURNING n').bind(k, until, now);
    const r = await db.batch([one(`${name}:${me()}`), one(`${name}:net:${net}`)]);
    if (r[0].results[0].n > max || r[1].results[0].n > max * 3) throw new No(429, 'Çok hızlı gidiyorsun, biraz sonra yeniden dene');
    if (Math.random() < .02) ctx.waitUntil(db.prepare('DELETE FROM hits WHERE until <= ?').bind(now).run());
  }
  const id = idText === undefined ? null : /^\d{1,15}$/.test(idText) ? +idText : NaN;
  if (Number.isNaN(id)) throw new No(404, 'Böyle bir şey yok');
  const row = async () => { const t = await db.prepare('SELECT id, who, likes, hidden FROM themes WHERE id = ?').bind(id).first(); if (!t || (t.hidden && t.who !== who)) throw new No(404, 'Bu tema artık yok'); return t; };

  if (what === 'me' && id === null && req.method === 'GET') {
    const r = await db.prepare('SELECT COUNT(*) AS shared, COALESCE(SUM(likes), 0) AS likes FROM themes WHERE who = ? AND hidden = 0').bind(me()).first();
    return json(r);
  }
  if (what !== 'themes') throw new No(404, 'Böyle bir şey yok');

  if (id === null && req.method === 'GET') {
    const sort = url.searchParams.get('sort') || 'top', page = Math.min(200, Math.max(0, parseInt(url.searchParams.get('page')) || 0)), q = plain(words(url.searchParams.get('q')));
    const cond = [], args = [];
    if (sort === 'mine') { cond.push('t.who = ?'); args.push(me()); } else cond.push('t.hidden = 0');
    if (q) { cond.push('instr(t.find, ?) > 0'); args.push(q); }
    const r = await db.prepare(`SELECT t.id, t.who, t.nick, t.body, t.likes, t.at, EXISTS (SELECT 1 FROM likes l WHERE l.theme = t.id AND l.who = ?) AS liked FROM themes t WHERE ${cond.join(' AND ')} ORDER BY ${sort === 'top' ? 't.likes DESC, t.id DESC' : 't.id DESC'} LIMIT ? OFFSET ?`).bind(who || '', ...args, PAGE + 1, page * PAGE).all();
    return json({ more: r.results.length > PAGE, themes: r.results.slice(0, PAGE).map(t => ({ id: t.id, by: t.nick, theme: JSON.parse(t.body), likes: t.likes, at: t.at, mine: !!who && t.who === who, liked: !!t.liked })) });
  }
  if (id === null && req.method === 'POST') {
    me(); const text = await req.text(); if (text.length > BODY) throw new No(413, 'Bu geçerli bir tema değil');
    let d; try { d = JSON.parse(text); } catch { throw new No(400, 'Bu geçerli bir tema değil'); }
    const t = theme(d && d.theme), nick = words(d.nick);
    if (rude(t.name) || rude(nick)) throw new No(400, 'Bu ad burada kullanılamıyor, başka bir ad seç');
    const [a, b] = [lum(t.text), lum(t.bg)].sort((x, y) => y - x); if ((a + .05) / (b + .05) < 3) throw new No(400, 'Yazı rengi zeminde okunmuyor, önce onu düzelt');
    await limit('share', 5, 86400);
    const { name, ...rest } = t, look = await hash(JSON.stringify(rest));
    const r = await db.prepare('INSERT INTO themes (who, nick, name, find, body, look, at) VALUES (?, ?, ?, ?, ?, ?, ?) ON CONFLICT (look) DO NOTHING RETURNING id').bind(who, nick, name, plain(name + ' ' + nick), JSON.stringify(t), look, now).first();
    if (!r) throw new No(409, 'Bu tema zaten paylaşılmış');
    return json({ id: r.id }, 201);
  }
  if (id !== null && !act && req.method === 'DELETE') {
    const t = await row(); if (t.who !== me()) throw new No(403, 'Bu tema senin değil');
    await db.batch(['DELETE FROM themes WHERE id = ?', 'DELETE FROM likes WHERE theme = ?', 'DELETE FROM reports WHERE theme = ?'].map(s => db.prepare(s).bind(id)));
    return json({ ok: true });
  }
  if (id !== null && act === 'like' && (req.method === 'PUT' || req.method === 'DELETE')) {
    me(); await limit('like', 60, 3600); const t = await row(), on = req.method === 'PUT';
    if (t.who === who) throw new No(403, 'Kendi temanı beğenemezsin');
    // One like for a device, and only a few from the same address, or keys made by the dozen would lift a theme to the top.
    if (on) await db.prepare('INSERT INTO likes (theme, who, net) SELECT ?1, ?2, ?3 WHERE (SELECT COUNT(*) FROM likes WHERE theme = ?1 AND net = ?3) < ?4 ON CONFLICT DO NOTHING').bind(id, who, net, NET_LIKES).run();
    else await db.prepare('DELETE FROM likes WHERE theme = ? AND who = ?').bind(id, who).run();
    const r = await db.batch([db.prepare('UPDATE themes SET likes = (SELECT COUNT(*) FROM likes WHERE theme = ?1) WHERE id = ?1 RETURNING likes').bind(id), db.prepare('SELECT 1 AS yes FROM likes WHERE theme = ? AND who = ?').bind(id, who)]);
    const liked = r[1].results.length > 0; if (on && !liked) throw new No(429, 'Bu internetten bu temaya yeterince beğeni geldi');
    return json({ liked, likes: r[0].results[0].likes });
  }
  if (id !== null && act === 'report' && req.method === 'POST') {
    me(); await limit('report', 10, 86400); const t = await row(); if (t.who === who) throw new No(403, 'Bu tema senin, istersen kaldırabilirsin');
    // Counted by address: several keys on one connection are one voice.
    await db.batch([db.prepare('INSERT INTO reports (theme, who, net) VALUES (?, ?, ?) ON CONFLICT DO NOTHING').bind(id, who, net),
      db.prepare('UPDATE themes SET reports = (SELECT COUNT(DISTINCT net) FROM reports WHERE theme = ?1) WHERE id = ?1').bind(id),
      db.prepare('UPDATE themes SET hidden = 1 WHERE id = ? AND hidden = 0 AND reports >= ? AND reports * 5 >= likes').bind(id, HIDE_AT)]);
    return json({ ok: true });
  }
  throw new No(404, 'Böyle bir şey yok');
}
