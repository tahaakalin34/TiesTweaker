// node --test cloud/test
import { test } from 'node:test'; import assert from 'node:assert/strict'; import worker from '../worker.js'; import { open, env, ctx } from './local.mjs';
const key = n => n.toString(16).padStart(64, '0'), T = (over = {}) => ({ v: 1, name: 'Gece', base: 'flat', bg: '#000000', card: '#111111', text: '#FFFFFF', line: '#333333', accent: '#FF8800', accent2: '#0088FF', pattern: 'none', sound: 'modern', radius: 4, icon: '.'.repeat(256), ...over });
function world() { const db = open(), e = env(db); return { db, async go(method, path, { k, body, ip = '1.1.1.1' } = {}) { const r = await worker.fetch(new Request('https://x/v1' + path, { method, headers: { ...(k ? { authorization: 'Bearer ' + key(k) } : {}), 'cf-connecting-ip': ip }, body: body === undefined ? undefined : typeof body === 'string' ? body : JSON.stringify(body) }), e, ctx); return { s: r.status, ...(await r.json()) }; } }; }
const color = i => '#' + (0x100000 + i * 4097).toString(16).toUpperCase().padStart(6, '0');

test('share, list, like, order, drop', async () => {
  const w = world(), a = await w.go('POST', '/themes', { k: 1, body: { theme: T(), nick: 'Ece' } }), b = await w.go('POST', '/themes', { k: 2, body: { theme: T({ name: 'Şafak', accent: '#00FF00' }), nick: '' }, ip: '2.2.2.2' });
  assert.equal(a.s, 201); assert.equal(b.s, 201);
  let l = await w.go('GET', '/themes?sort=top'); assert.deepEqual(l.themes.map(t => t.id), [b.id, a.id]); assert.equal(l.themes[1].by, 'Ece'); assert.equal(l.themes[0].mine, false); assert.ok(!JSON.stringify(l).includes('who'));
  assert.deepEqual(await w.go('PUT', `/themes/${a.id}/like`, { k: 3 }), { s: 200, liked: true, likes: 1 }); assert.equal((await w.go('PUT', `/themes/${a.id}/like`, { k: 3 })).likes, 1);
  l = await w.go('GET', '/themes?sort=top', { k: 3 }); assert.deepEqual(l.themes.map(t => [t.id, t.likes, t.liked]), [[a.id, 1, true], [b.id, 0, false]]);
  assert.equal((await w.go('PUT', `/themes/${a.id}/like`, { k: 1 })).s, 403); assert.deepEqual(await w.go('GET', '/me', { k: 1 }), { s: 200, shared: 1, likes: 1 });
  assert.deepEqual(await w.go('DELETE', `/themes/${a.id}/like`, { k: 3 }), { s: 200, liked: false, likes: 0 });
  assert.equal((await w.go('DELETE', `/themes/${a.id}`, { k: 2 })).s, 403); assert.equal((await w.go('DELETE', `/themes/${a.id}`, { k: 1 })).s, 200); assert.equal((await w.go('GET', '/themes')).themes.length, 1);
  assert.equal((await w.go('GET', '/themes?sort=mine', { k: 2 })).themes[0].mine, true); assert.equal((await w.go('GET', '/themes?sort=mine')).s, 401);
});
test('search is kind to Turkish letters and safe', async () => {
  const w = world(); await w.go('POST', '/themes', { k: 1, body: { theme: T({ name: 'Işıklı Şafak' }), nick: 'Çağrı' } });
  for (const q of ['isikli', 'ŞAFAK', 'cagri']) assert.equal((await w.go('GET', '/themes?q=' + encodeURIComponent(q))).themes.length, 1, q);
  for (const q of ['%', '_', "' OR 1=1 --"]) assert.equal((await w.go('GET', '/themes?q=' + encodeURIComponent(q))).themes.length, 0, q);
});
test('bad themes are refused, extras dropped', async () => {
  const w = world();
  for (const bad of [{ bg: 'red' }, { bg: '#000000;}' }, { radius: 99 }, { radius: 1.5 }, { icon: 'x' }, { base: 'evil' }, { v: 2 }, { name: ' ' }, { name: 'S1KT1R git' }, { text: '#050505' }]) assert.equal((await w.go('POST', '/themes', { k: 1, body: { theme: T(bad), nick: '' } })).s, 400, JSON.stringify(bad));
  assert.equal((await w.go('POST', '/themes', { k: 1, body: '{' })).s, 400); assert.equal((await w.go('POST', '/themes', { k: 1, body: 'x'.repeat(3000) })).s, 413); assert.equal((await w.go('POST', '/themes', { body: { theme: T() } })).s, 401);
  await w.go('POST', '/themes', { k: 1, body: { theme: { ...T({ name: '<b>Ad</b>' }), html: '<script>' }, nick: 'a\u0000<i>' } }); const t = (await w.go('GET', '/themes')).themes[0]; assert.equal(t.theme.name, 'bAd/b'); assert.equal(t.theme.html, undefined); assert.equal(t.by, 'ai');
});
test('innocent words pass the filter', async () => { const w = world(); let i = 0; for (const name of ['Klasik', 'Müzik', 'Gotik', 'Epic', 'Picasso', 'Sıkı Dostlar', 'Ocak']) { const r = await w.go('POST', '/themes', { k: ++i, ip: i + '.9.9.9', body: { theme: T({ name, accent: color(i) }), nick: '' } }); assert.equal(r.s, 201, name + ' ' + r.error); } });
test('the same look only once', async () => { const w = world(); await w.go('POST', '/themes', { k: 1, body: { theme: T(), nick: '' } }); assert.equal((await w.go('POST', '/themes', { k: 2, body: { theme: T({ name: 'Çalıntı' }), nick: '' } })).s, 409); });
test('one address cannot lift or hide a theme alone', async () => {
  const w = world(), { id } = await w.go('POST', '/themes', { k: 1, body: { theme: T(), nick: '' } });
  const r = []; for (let k = 10; k < 18; k++) r.push((await w.go('PUT', `/themes/${id}/like`, { k, ip: '5.5.5.5' })).s); assert.deepEqual(r, [200, 200, 200, 200, 200, 429, 429, 429]); assert.equal((await w.go('GET', '/themes')).themes[0].likes, 5);
  for (let k = 20; k < 28; k++) await w.go('POST', `/themes/${id}/report`, { k, ip: '6.6.6.6' }); assert.equal((await w.go('GET', '/themes')).themes.length, 1);
  for (let k = 30; k < 33; k++) await w.go('POST', `/themes/${id}/report`, { k, ip: k + '.1.1.1' }); assert.equal((await w.go('GET', '/themes')).themes.length, 0); assert.equal((await w.go('PUT', `/themes/${id}/like`, { k: 40 })).s, 404);
});
test('limits and pages', async () => {
  const w = world(); const r = []; for (let i = 0; i < 7; i++) r.push((await w.go('POST', '/themes', { k: 1, body: { theme: T({ accent: color(i) }), nick: '' } })).s); assert.deepEqual(r, [201, 201, 201, 201, 201, 429, 429]);
  for (let i = 10; i < 35; i++) await w.go('POST', '/themes', { k: i, ip: i + '.2.2.2', body: { theme: T({ accent: color(i) }), nick: '' } });
  const a = await w.go('GET', '/themes?sort=new'), b = await w.go('GET', '/themes?sort=new&page=1'); assert.deepEqual([a.themes.length, a.more, b.themes.length, b.more], [24, true, 6, false]); assert.equal(new Set([...a.themes, ...b.themes].map(t => t.id)).size, 30);
});
test('unknown addresses', async () => { const w = world(); for (const p of ['/x', '/themes/abc', '/themes/1/like/2']) assert.equal((await w.go('GET', p)).s, 404, p); });
