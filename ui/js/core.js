/* =========================================================
   Ties Tweaker core: helpers, pixel icons, small dialogs
   ========================================================= */
LANG.page(document.body);
window.AL = (function(){
  const AL = { pages: {} };
  AL.invoke = (cmd, args) => window.__TAURI__.core.invoke(cmd, args);
  AL.on = (name, fn) => window.__TAURI__.event.listen(name, e => fn(e.payload));
  /** Only what is named changes: other windows keep theirs. */
  AL.setPrefs = patch => AL.invoke('set_prefs', { prefs: patch });
  const root = document.documentElement;
  AL.$ = (s, r=document) => r.querySelector(s);
  AL.$$ = (s, r=document) => [...r.querySelectorAll(s)];
  AL.esc = s => String(s ?? '').replace(/[&<>"']/g, c => ({'&':'&amp;','<':'&lt;','>':'&gt;','"':'&quot;',"'":'&#39;'}[c]));
  AL.reduce = matchMedia('(prefers-reduced-motion: reduce)').matches;
  AL.store = {
    get(k, d){ try { const v = localStorage.getItem('ties-'+k); return v == null ? d : JSON.parse(v); } catch(e){ return d; } },
    set(k, v){ try { localStorage.setItem('ties-'+k, JSON.stringify(v)); } catch(e){} }
  };
  AL.clamp = (v,a,b) => Math.max(a, Math.min(b, v));
  AL.median = a => { if(!a.length) return 0; const s=[...a].sort((x,y)=>x-y), m=s.length>>1; return s.length%2 ? s[m] : (s[m-1]+s[m])/2; };
  AL.copy = async (text, btn) => {
    try { await navigator.clipboard.writeText(text); if(btn){ const o=btn.textContent; btn.textContent=T('Kopyalandı ✓'); setTimeout(()=>btn.textContent=o,1400);} }
    catch(e){ if(btn){ btn.textContent=T('Elle kopyala'); } }
  };

  /* ---------- 8-bit pixel icons ---------- */
  function genMoon(){
    const m=[];
    for(let y=0;y<16;y++){let r='';for(let x=0;x<16;x++){
      const cx=x+.5,cy=y+.5,d=Math.hypot(cx-8,cy-8);
      r+=(d<=6.6&&Math.hypot(cx-11,cy-5.4)>5.3)?((d>5.3&&cx<8)?'+':'#'):'.';
    }m.push(r.split(''));}
    [[3,9],[5,12],[4,6],[6,10]].forEach(([x,y])=>{ if(m[y][x]==='#') m[y][x]='x'; });
    return m.map(r=>r.join(''));
  }
  function genSun(){
    const m=[];
    for(let y=0;y<16;y++){let r='';for(let x=0;x<16;x++){
      const cx=x+.5,cy=y+.5,dx=cx-8,dy=cy-8,d=Math.hypot(dx,dy);let c='.';
      if(d<=4.1) c=(dx<-.5&&dy<-.5&&d>2.2)?'+':'#';
      else if(d>=5.4&&d<=7.6){const a=Math.atan2(dy,dx),k=Math.round(a/(Math.PI/4))*(Math.PI/4);if(Math.abs(a-k)*d<.85)c='x';}
      r+=c;}m.push(r);}
    return m;
  }
  AL.ICONS = {
    dark:{map:genMoon(),pal:{'#':'#E9E4D0','+':'#FFFFFF','x':'#9A9385'},sh:'#1B1D24'},
    light:{map:genSun(),pal:{'#':'#FFC23A','+':'#FFE89A','x':'#E0761F'},sh:'#5A3A12'},
    sepia:{map:["................","..xxxxxxxxxxxx..","...#++++++++#...","...#++++++++#...","....#++++++#....",".....#++++#.....","......#++#......",".......##.......","......#.+#......",".....#..+.#.....","....#...+..#....","...#...+++..#...","...#.++++++.#...","..xxxxxxxxxxxx..","................","................"],
      pal:{'#':'#D9C39A','+':'#E8B44A','x':'#6B4423'},sh:'#2B1E14'},
    larp:{map:["................","....########....","...##########...","..#+##########..","..+###########..","..##xxx##xxx##..","..##xxx##xxx##..","..###xx##xx###..","..#####xx#####..","...##########...","...#x#x##x#x#...","....########....",".....g....g.....","................","................","................"],
      pal:{'#':'#F2E6CF','+':'#FFFFFF','x':'#3B0A0F','g':'#B8955A'},sh:'#000000'},
    witch:{map:["............##....","..........####....",".........#++#.....","........#++##.....",".......#++##......",".......#++#.......","......#++++#......","......#++y+#......",".....#++yyy+#.....",".....#+++y++#.....",".....#++++++#.....","....#++++++++#....","....#+y++++++#....","....#++++++y+#....","...#++++++++++#...","...yyyyywwyyyyy...","...yyyyywwyyyyy...","..#++++++++++++#..",".#++++++++++++++#.","#++++++++++++++++#",".################."],
      pal:{'#':'#5A33B0','+':'#8D5CF0','y':'#FFD84D','w':'#FFFFFF'},sh:'#0A0418'}
  };
  /** The picture of an own theme, and the one that belongs to what is worn now (none in Basic). */
  AL.ownIcon = t => ({ map: t.icon.match(/.{16}/g), pal: { 1: t.accent, 2: t.accent2, 3: OWN.vars(t).v['--text'], 4: t.line }, sh: OWN.mix(t.bg, '#000000', .55) });
  AL.lookIcon = l => l.style === 'arcade' ? AL.ICONS[l.arcade] : l.style === 'own' && /[1-4]/.test(l.own.icon) ? AL.ownIcon(l.own) : null;
  AL.pixelSVG = ({map,pal,sh}) => {
    const h=map.length,w=map[0].length;let s='',f='';
    map.forEach((row,y)=>[...row].forEach((c,x)=>{ if(c==='.')return;
      s+=`<rect x="${x+1}" y="${y+1}" width="1" height="1"/>`;
      f+=`<rect x="${x}" y="${y}" width="1.03" height="1.03" fill="${pal[c]}"/>`; }));
    return `<svg viewBox="0 0 ${w+1} ${h+1}" shape-rendering="crispEdges" xmlns="http://www.w3.org/2000/svg" aria-hidden="true"><g fill="${sh}" opacity=".85">${s}</g>${f}</svg>`;
  };

  /** The frame ruler: filled up to `pct`; `high` warms the end when a full scale is bad news. */
  AL.meter = (pct, high) => `<span class="meter${high ? ' high' : ''}" style="--p:${AL.clamp(pct, 0, 100)}%" aria-hidden="true"></span>`;

  /** Same ruler, but Arcade themes show it too, as a row of blocks. */
  AL.bar = (pct, high) => AL.meter(pct, high).replace('class="meter', 'class="meter meter--all');
  /** One thin line per measurement: tall = slow, red = lost. */
  AL.ticks = (graph, max) => `<span class="ticks" aria-hidden="true">${graph.map(v => v == null ? '<i class="lost"></i>' : `<i style="--h:${AL.clamp(100 * v / max, 6, 100).toFixed(0)}%"></i>`).join('')}</span>`;
  AL.num = (n, d = 0) => Number(n).toLocaleString(LANG.locale, { minimumFractionDigits: d, maximumFractionDigits: d });
  AL.mb = n => n >= 1024 ? AL.num(n / 1024, 1) + ' GB' : AL.num(n) + ' MB';

  /** A plain on/off switch. `on` null = cannot be read, so it cannot be changed either. */
  AL.sw = (label, on, attr = '') => `<button type="button" class="sw" role="switch" aria-checked="${on === true}" aria-label="${AL.esc(label)}" ${attr}${on == null ? ' disabled' : ''}></button>`;
  /** A short message at the bottom. A new one waits until the last has been up long enough to read. */
  let hide, next, free = 0;
  AL.toast = text => {
    const at = Date.now();
    if (at < free) { clearTimeout(next); const go = () => AL.toast(text); next = setTimeout(go, free - at + 50); return; }
    const t = AL.$('#toast'); t.textContent = text; t.classList.add('show'); free = at + 2500;
    clearTimeout(hide); hide = setTimeout(() => t.classList.remove('show'), 6000);
  };
  /** Asks yes or no in the window itself. */
  AL.ask = async (title, text, yes) => (await AL.choose(title, `<p>${AL.esc(text)}</p>`, [['', T('Vazgeç')], ['yes', yes, true]])).v === 'yes';
  /** A question with its own answers: [value, label, main one?]. Gives back { v: the answer, f: fields in the text }. */
  AL.choose = (title, html, answers) => new Promise(done => {
    const d = document.createElement('dialog'); d.className = 'ask';
    d.innerHTML = `<form method="dialog"><h2>${AL.esc(title)}</h2>${html}<div class="bar">${answers.map(([v, n, main]) => `<button class="btn${main ? ' btn--primary' : ''}" value="${AL.esc(v)}"${main ? ' autofocus' : ''}>${AL.esc(n)}</button>`).join('')}</div></form>`;
    d.addEventListener('close', () => { const f = Object.fromEntries(new FormData(AL.$('form', d))); d.remove(); done({ v: d.returnValue, f }); });
    document.body.append(d); d.showModal();
  });
  /** Tells a page's view where to be, one request after the other: a late "out of sight" must not win. `again` = nothing was there yet. */
  let line = Promise.resolve();
  AL.place = (v, over, again) => { line = line.then(() => AL.invoke('dock_place', { x: v[0], y: v[1], w: v[2], h: v[3], over })).then(ok => { if (ok === false && v[2]) again(); }, () => { if (v[2]) again(); }); };
  return AL;
})();
