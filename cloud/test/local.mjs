// Runs the worker on this PC with Node's own SQLite standing in for D1. Usage: node cloud/test/local.mjs [port] [database file]
import { DatabaseSync } from 'node:sqlite'; import { createServer } from 'node:http'; import { readFileSync } from 'node:fs';
import worker from '../worker.js';
export function binding(db) {
  const stmt = (sql, args = []) => ({ bind: (...a) => stmt(sql, a), run1() { const s = db.prepare(sql), numbered = /\?\d/.test(sql); const p = numbered ? [Object.fromEntries(args.map((v, i) => ['?' + (i + 1), v]))] : args; return { results: s.all(...p).map(r => ({ ...r })) }; },
    async all() { return this.run1(); }, async run() { return this.run1(); }, async first() { return this.run1().results[0] ?? null; } });
  return { prepare: sql => stmt(sql), async batch(list) { db.exec('BEGIN'); try { const r = list.map(s => s.run1()); db.exec('COMMIT'); return r; } catch (e) { db.exec('ROLLBACK'); throw e; } } };
}
export function open(file = ':memory:') { const db = new DatabaseSync(file); db.exec(readFileSync(new URL('../schema.sql', import.meta.url), 'utf8')); return db; }
export const env = db => ({ DB: binding(db), SALT: 'only-for-tests-0123456789' }), ctx = { waitUntil: p => p.catch(() => {}) };
export function serve(port, db) {
  const s = createServer(async (q, a) => { const parts = []; for await (const c of q) parts.push(c); const r = await worker.fetch(new Request(`http://127.0.0.1:${port}${q.url}`, { method: q.method, headers: q.headers, body: parts.length ? Buffer.concat(parts) : undefined }), env(db), ctx); a.writeHead(r.status, Object.fromEntries(r.headers)); a.end(Buffer.from(await r.arrayBuffer())); });
  return new Promise(r => s.listen(port, '127.0.0.1', () => r(s)));
}
if (process.argv[1] && import.meta.url.endsWith(process.argv[1].replace(/\\/g, '/').split('/').pop())) { const port = +(process.argv[2] || 8799); await serve(port, open(process.argv[3])); console.log('http://127.0.0.1:' + port); }
