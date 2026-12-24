/* Changes the look with a circle that grows from the click, and builds the theme picker used in the menu and in Settings. */
(function () {
  const { $, $$, esc } = AL, root = document.documentElement;
  const ANIMATED = ['style', 'mode', 'accent', 'arcade', 'ground', 'nav', 'own'];
  const SPEED = { fast: .55, normal: 1, slow: 1.8 };
  const ARCADE = { sepia: T('Sepya'), light: T('Aydınlık'), dark: T('Karanlık'), larp: 'LARP', witch: T('Büyücü') };
  /** Themes made here or taken from the community: { id, cloud: number there, by: who made it, t }. */
  AL.myThemes = () => { const l = AL.store.get('mine', []); return (Array.isArray(l) ? l : []).map(m => ({ id: String(m.id), cloud: Number.isInteger(m.cloud) ? m.cloud : null, by: typeof m.by === 'string' ? m.by.slice(0, 24) : null, t: OWN.clean(m.t) })).filter(m => m.t); };
  let locked = false;
  const listeners = [];
  AL.onLook = fn => listeners.push(fn);

  /** Where the change starts: the mouse, or the middle of the button for keyboard users. */
  function origin(e) {
    if (e && (e.clientX || e.clientY)) return [e.clientX, e.clientY];
    const r = e && e.target && e.target.getBoundingClientRect ? e.target.getBoundingClientRect() : { left: innerWidth / 2, top: innerHeight / 2, width: 0, height: 0 };
    return [r.left + r.width / 2, r.top + r.height / 2];
  }
  function commit(patch) { LOOK.save(patch); LOOK.apply(LOOK.now); listeners.forEach(fn => fn()); }

  /** Ignored while a change is still playing: the animation is also the cooldown. */
  AL.setLook = async (patch, e) => {
    const l = LOOK.now, changed = Object.keys(patch).filter(k => k === 'own' ? JSON.stringify(l[k]) !== JSON.stringify(patch[k]) : l[k] !== patch[k]);
    if (locked || !changed.length) return;
    const effect = patch.effect || l.effect;
    if (effect === 'off' || !changed.some(k => ANIMATED.includes(k)) || !document.startViewTransition) return commit(patch);
    locked = true;
    root.setAttribute('aria-busy', 'true');
    const next = { ...l, ...patch }, k = SPEED[next.speed], circle = effect === 'circle' && !AL.reduce && !changed.includes('nav');
    const [x, y] = origin(e), far = Math.hypot(Math.max(x, innerWidth - x), Math.max(y, innerHeight - y));
    const icon = (changed.includes('style') || changed.includes(next.style)) && AL.lookIcon(next), ov = $('#themeOverlay');
    const spread = 800 * k, hold = icon ? 1600 * k : 0;
    root.dataset.vt = circle ? 'circle' : 'fade';
    root.style.setProperty('--vt', (circle ? spread : 350 * k) + 'ms');
    try {
      const vt = document.startViewTransition(() => {
        commit(patch);
        if (icon) { ov.innerHTML = AL.pixelSVG(icon); ov.style.setProperty('--dur', hold + 'ms'); ov.classList.add('show'); }
      });
      const started = performance.now();
      await vt.ready;
      if (circle) root.animate({ clipPath: [`circle(0px at ${x}px ${y}px)`, `circle(${far}px at ${x}px ${y}px)`] }, { duration: spread, easing: 'cubic-bezier(.45,0,.2,1)', pseudoElement: '::view-transition-new(root)' });
      await vt.finished;
      await new Promise(r => setTimeout(r, Math.max(0, hold - (performance.now() - started))));
    } catch (err) { if (Object.keys(patch).some(p => JSON.stringify(LOOK.now[p]) !== JSON.stringify(patch[p]))) commit(patch); } // the window was hidden: change without the show
    ov.classList.remove('show'); ov.innerHTML = '';
    delete root.dataset.vt;
    root.removeAttribute('aria-busy');
    $('#themeStatus').textContent = T('Tema değişti');
    locked = false;
  };

  AL.lookName = () => { const l = LOOK.now; return l.style === 'own' ? l.own.name : l.style === 'arcade' ? ARCADE[l.arcade] : (l.mode === 'dark' ? T('Koyu') : T('Açık§tema')) + ', ' + (l.accent === 'custom' ? T('Özel') : LOOK.ACCENTS[l.accent][0]); };
  const opt = (patch, on, inner, cls = '', label = '') => `<button type="button" class="${cls}" data-look='${JSON.stringify(patch)}' aria-pressed="${on}"${label ? ` title="${label}" aria-label="${label}"` : ''}>${inner}</button>`;
  AL.pickerHTML = () => {
    const l = LOOK.now, basic = l.style === 'basic', own = l.style === 'own', all = AL.myThemes(), last = l.own || (all[0] && all[0].t), page = !!AL.pages.themes;
    const dot = name => { const c = LOOK.colors(l, name), label = name === 'custom' ? T('Özel') : LOOK.ACCENTS[name][0]; return opt({ accent: name }, l.accent === name, `<i style="background:linear-gradient(135deg,${c[0]},${c[1]})"></i>`, 'dot', label); };
    return `<div class="pick pick--wide">${opt({ style: 'basic' }, basic, 'Basic')}${opt({ style: 'arcade' }, l.style === 'arcade', 'Arcade')}${own || last ? `<button type="button" data-worn aria-pressed="${own}">${T`Benim`}</button>` : ''}</div>
      ${basic ? `<div class="pick pick--wide">${opt({ mode: 'dark' }, l.mode === 'dark', T('Koyu'))}${opt({ mode: 'light' }, l.mode === 'light', T('Açık§tema'))}</div>
        <div class="dots" role="group" aria-label="${T`Vurgu rengi`}">${[...Object.keys(LOOK.ACCENTS), 'custom'].map(dot).join('')}</div>`
      : own ? `${all.length ? `<div class="arcades">${all.slice(0, 8).map(m => `<button type="button" class="arcade" data-mine="${AL.esc(m.id)}" aria-pressed="${JSON.stringify(m.t) === JSON.stringify(l.own)}">${/[1-4]/.test(m.t.icon) ? AL.pixelSVG(AL.ownIcon(m.t)) : `<i class="swatch" style="background:linear-gradient(135deg,${m.t.bg} 50%,${m.t.accent} 50%)"></i>`}<span>${AL.esc(m.t.name)}</span></button>`).join('')}</div>` : ''}`
      : `<div class="arcades">${Object.keys(ARCADE).map(t => opt({ arcade: t }, l.arcade === t, AL.pixelSVG(AL.ICONS[t]) + `<span>${ARCADE[t]}</span>`, 'arcade')).join('')}</div>`}${page ? `<p class="toshop"><a href="#themes">${T`Kendi temanı yap`}</a><a href="#community">${T`Topluluk`}</a></p>` : ''}`;
  };
  /** Redraws a picker in place and keeps the keyboard where it was. */
  function draw(box) {
    const at = box.contains(document.activeElement) ? document.activeElement.dataset.look : null;
    box.innerHTML = AL.pickerHTML();
    if (at) { const b = $$('[data-look]', box).find(x => x.dataset.look === at); if (b) b.focus({ preventScroll: true }); }
  }
  document.addEventListener('click', e => { const b = e.target.closest('[data-look]'); if (b) AL.setLook(JSON.parse(b.dataset.look), e); else if (e.target.closest('[data-worn]')) { const t = LOOK.now.own || (AL.myThemes()[0] || {}).t; if (t) AL.setLook({ style: 'own', own: t }, e); } });
  AL.initThemes = () => {
    const all = () => { $$('.picker').forEach(draw); $('#lookName').textContent = AL.lookName(); AL.showMark(); };
    AL.onLook(all); all();
    addEventListener('look', () => listeners.forEach(fn => fn()));
  };
})();
