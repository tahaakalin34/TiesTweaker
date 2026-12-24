/* Moving around with arrow keys or a gamepad, for the screens used from the sofa: console mode and the overlay.
   Anything marked data-f can be reached; the nearest one in the pressed direction gets the focus. */
(function () {
  const { $, $$ } = AL, root = document.documentElement;
  /** o: scope() -> element, back(), tab(±1), option(), menu(), first() -> element to start from */
  AL.nav = o => {
    const dialog = () => $$('dialog[open]').pop();
    const scope = () => dialog() || o.scope();
    const list = () => $$(dialog() ? 'button,input,select,a[href]' : '[data-f]', scope()).filter(e => !e.disabled && e.offsetParent !== null && !e.closest('[inert]'));
    const mode = m => { if (root.dataset.input !== m) { root.dataset.input = m; if (o.mode) o.mode(m); } };
    function show(e, quiet) {
      if (!e) return;
      e.focus({ preventScroll: true });
      e.scrollIntoView({ block: 'nearest', inline: e.closest('.shelf') ? 'center' : 'nearest', behavior: AL.reduce ? 'auto' : 'smooth' });
      if (!quiet) AL.sound('move');
    }
    /** Nearest thing that way. Sideways stays in the same row; up and down may drift. */
    function toward(dir) {
      const all = list(), at = document.activeElement;
      if (!all.includes(at)) return show((o.first && all.includes(o.first()) && o.first()) || all[0]);
      const a = at.getBoundingClientRect(), side = dir === 'left' || dir === 'right', plus = dir === 'right' || dir === 'down';
      const [s, e, cs, ce] = side ? ['left', 'right', 'top', 'bottom'] : ['top', 'bottom', 'left', 'right'];
      let best, score = Infinity;
      for (const el of all) {
        if (el === at) continue;
        const b = el.getBoundingClientRect(), gap = plus ? b[s] - a[e] : a[s] - b[e], mid = ((b[s] + b[e]) - (a[s] + a[e])) / 2 * (plus ? 1 : -1);
        if (mid <= 2 || gap < -Math.min(a[e] - a[s], b[e] - b[s]) / 2) continue;
        const apart = Math.max(0, b[cs] - a[ce], a[cs] - b[ce]), off = Math.abs((b[cs] + b[ce]) - (a[cs] + a[ce])) / 2;
        if (side && apart > 0) continue;
        const n = Math.max(gap, 0) + apart * (side ? 4 : .4) + off * .1;
        if (n < score) { score = n; best = el; }
      }
      if (best) show(best);
    }
    function move(dir) {
      const e = document.activeElement;
      if (e && e.type === 'range' && (dir === 'left' || dir === 'right') && scope().contains(e)) { // sliders take left and right
        const step = (+e.step || 1) * (e.max > 200 ? 25 : e.step > 1 ? 1 : 5);
        e.value = +e.value + (dir === 'right' ? step : -step); e.dispatchEvent(new Event('input', { bubbles: true })); e.dispatchEvent(new Event('change', { bubbles: true })); AL.sound('move'); return;
      }
      toward(dir);
    }
    const back = () => { const d = dialog(); if (d) { AL.sound('back'); d.close(''); } else o.back(); };
    const press = () => { const e = document.activeElement; if (e && list().includes(e)) { if (e.tagName === 'INPUT' && e.type !== 'checkbox') return; e.click(); } else toward('down'); };

    addEventListener('keydown', e => {
      if (o.busy && o.busy(e)) return;
      const typing = e.target.matches && e.target.matches('input:not([type=range]):not([type=checkbox])'), dir = { ArrowLeft: 'left', ArrowRight: 'right', ArrowUp: 'up', ArrowDown: 'down' }[e.key];
      if (!['Control', 'Alt', 'Shift', 'Meta'].includes(e.key)) mode('key');
      if (dir) { if (typing && (dir === 'left' || dir === 'right')) return; e.preventDefault(); move(dir); }
      else if (e.key === 'Escape' || (e.key === 'Backspace' && !typing)) { e.preventDefault(); if (!e.repeat) back(); }
      else if (e.key === 'PageUp' || e.key === 'PageDown') { e.preventDefault(); if (!dialog() && o.tab) o.tab(e.key === 'PageDown' ? 1 : -1); }
      else if (e.key === 'F2') { e.preventDefault(); if (!dialog() && o.option) o.option(); }
      else if (!typing && !dialog() && o.letter && e.key.length === 1 && !e.ctrlKey && !e.altKey && e.key !== ' ') o.letter(e.key);
    });
    addEventListener('pointermove', e => { if (e.movementX || e.movementY) mode('mouse'); });

    // Gamepad: a page only hears it while its window has the focus.
    let held = {}, since = 0, last = 0;
    const NAMES = { 0: 'a', 1: 'b', 2: 'x', 3: 'y', 4: 'lb', 5: 'rb', 9: 'menu', 12: 'up', 13: 'down', 14: 'left', 15: 'right' };
    function read(now) {
      const p = [...navigator.getGamepads()].find(p => p && p.connected);
      const on = {};
      if (p) {
        for (const i in NAMES) if (p.buttons[i] && p.buttons[i].pressed) on[NAMES[i]] = true;
        const [x, y] = p.axes; if (Math.abs(x) > .55 || Math.abs(y) > .55) on[Math.abs(x) > Math.abs(y) ? (x > 0 ? 'right' : 'left') : (y > 0 ? 'down' : 'up')] = true;
      }
      for (const n in on) {
        const dir = ['up', 'down', 'left', 'right'].includes(n), fresh = !held[n];
        if (!fresh && !(dir && now - since > 380 && now - last > 95)) continue;
        if (fresh) since = now;
        last = now; mode('pad');
        if (o.busy && o.busy({ pad: n, key: n })) continue;
        if (dir) move(n); else if (n === 'a') press(); else if (n === 'b') back(); else if (dialog()) continue;
        else if (n === 'x' && o.option) o.option(); else if (n === 'menu' && o.menu) o.menu(); else if ((n === 'lb' || n === 'rb') && o.tab) o.tab(n === 'rb' ? 1 : -1); else if (n === 'y' && o.y) o.y();
      }
      held = on;
    }
    const loop = now => { if (document.hasFocus()) { read(now); requestAnimationFrame(loop); } else { held = { a: true, b: true }; setTimeout(() => requestAnimationFrame(loop), 300); } };
    requestAnimationFrame(loop);
    return { show, move, start: () => show((o.first && o.first()) || list()[0], true) };
  };

  /** Asked once, the first time console mode or the overlay is opened. */
  AL.askBorderless = async () => {
    const p = await AL.invoke('get_prefs'); if (p.borderless !== 'ask') return;
    const d = document.createElement('dialog'); d.className = 'ask';
    d.innerHTML = `<h2>${T`Oyunlar çerçevesiz tam ekrana geçsin mi?`}</h2><p>${T`Overlay, tam ekranı tamamen kaplayan oyunların üstünde görünemez. Evet dersen oyunların penceresini açıldıklarında çerçevesiz tam ekrana çeviririz.`}</p><p>${T`Hile korumalı oyunlara hiç dokunmayız, onlarda bunu oyunun kendi görüntü ayarından seç. Kararını Ayarlar'dan değiştirebilirsin.`}</p><form method="dialog" class="bar"><button class="btn" value="off">${T`Hayır, dokunma`}</button><button class="btn btn--primary" value="all">${T`Evet, hepsini geçir`}</button></form>`;
    document.body.append(d); d.showModal(); $('.btn--primary', d).focus();
    await new Promise(r => d.addEventListener('close', r)); d.remove();
    if (d.returnValue) await AL.setPrefs({ borderless: d.returnValue }); // Esc: ask again next time
  };
})();
