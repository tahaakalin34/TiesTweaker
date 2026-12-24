/* Every sound is made here, note by note: no files. Basic is soft and short, each Arcade theme has its own old chip. */
(function () {
  let ctx, out, on = false, gentle = true, clicks = 'all', volume = .6;
  const load = p => { on = p.consoleSounds; gentle = p.gentle; clicks = p.clicks; volume = p.volume / 100; if (out) out.gain.value = volume * .5; };
  AL.invoke('get_prefs').then(load).catch(() => {}); AL.on('prefs', load);
  // wave, base note (Hz), scale steps
  const CHIP = { sepia: ['triangle', 262, [0, 4, 7, 12]], light: ['square', 330, [0, 4, 7, 12]], dark: ['square', 220, [0, 3, 7, 10]], larp: ['sawtooth', 147, [0, 7, 12, 15]], witch: ['triangle', 392, [0, 4, 8, 12]], modern: ['sine', 294, [0, 7, 12, 19]] };
  // [scale step, start, length, loudness]
  const TUNES = {
    open: [[0, 0, .5, .5], [1, .09, .5, .5], [2, .18, .55, .5], [3, .28, .9, .6]], close: [[3, 0, .3, .5], [1, .08, .3, .5], [0, .17, .6, .5]],
    move: [[2, 0, .05, .2]], tab: [[1, 0, .06, .3], [2, .05, .08, .3]], ok: [[2, 0, .08, .4], [3, .06, .16, .45]], back: [[2, 0, .07, .35], [0, .06, .14, .35]],
    launch: [[0, 0, .2, .6], [1, .1, .2, .6], [2, .2, .2, .6], [3, .3, .25, .65], [2, .42, .2, .4], [3, .52, 1.1, .7]], error: [[0, 0, .14, .5], [0, .17, .22, .5]],
    // The desktop window: quieter, and over at once.
    tap: [[1, 0, .07, .22]], hover: [[3, 0, .025, .045]], on: [[1, 0, .07, .24], [3, .055, .12, .26]], off: [[3, 0, .07, .24], [1, .055, .12, .24]], page: [[0, 0, .06, .2], [2, .045, .1, .22]],
    // The tour climbs one step at a time.
    step1: [[0, 0, .1, .3], [1, .07, .3, .32]], step2: [[1, 0, .1, .3], [2, .07, .3, .32]], step3: [[2, 0, .1, .3], [3, .07, .3, .32]]
  };
  // Gentle: the same tunes as a muffled low hum, and the long ones cut to two notes.
  const CALM = { open: [[0, 0, .4, .4], [1, .12, .6, .4]], close: [[1, 0, .3, .35], [0, .12, .5, .35]], launch: [[0, 0, .4, .4], [2, .15, .8, .4]], error: [[0, 0, .3, .4]], hover: [[1, 0, .04, .03]] };
  let last = 0;
  /** `sure`: asked for right now, such as trying out the volume. */
  AL.sound = (name, sure) => { if (on || sure) play(name); };
  /** Sounds of the desktop window; `hover` only when those are wanted too. */
  AL.click = name => { if (clicks === 'all' || (clicks === 'click' && name !== 'hover')) play(name); };
  function play(name) {
    if (!volume) return;
    if (name === 'move' && performance.now() - last < 45) return; // held direction key
    last = performance.now();
    try {
      if (!ctx) { ctx = new AudioContext(); out = ctx.createGain(); out.gain.value = volume * .5; out.connect(ctx.destination); }
      if (ctx.state === 'suspended') ctx.resume();
      const theme = LOOK.on.style === 'own' ? LOOK.on.own.sound : document.documentElement.dataset.theme, [wave, base, steps] = CHIP[theme] || CHIP.modern, soft = gentle || theme === 'modern', t0 = ctx.currentTime + .01;
      for (const [s, at, len, loud] of (gentle && CALM[name]) || TUNES[name] || []) {
        const o = ctx.createOscillator(), g = ctx.createGain(), f = ctx.createBiquadFilter();
        o.type = gentle ? 'sine' : wave; o.frequency.value = (gentle ? base / (base > 250 ? 2 : 1) : base) * 2 ** ((steps[s] + (name === 'error' ? -8 : 0)) / 12);
        if (!soft) o.frequency.setValueAtTime(o.frequency.value * 1.5, t0 + at), o.frequency.setValueAtTime(o.frequency.value, t0 + at + .018); // the blip of a chip
        f.type = 'lowpass'; f.frequency.value = gentle ? 700 : soft ? 2600 : wave === 'triangle' ? 9000 : 3400;
        g.gain.setValueAtTime(0, t0 + at); g.gain.linearRampToValueAtTime(loud * (gentle ? .6 : wave === 'square' || wave === 'sawtooth' ? .3 : .8), t0 + at + (gentle ? .02 : soft ? .012 : .003)); g.gain.exponentialRampToValueAtTime(.0008, t0 + at + len);
        o.connect(f).connect(g).connect(out); o.start(t0 + at); o.stop(t0 + at + len + .05);
      }
    } catch (e) {} // no sound card is no reason to stop
  }

  if (!document.documentElement.hasAttribute('data-clicks')) return;
  const WHAT = 'button,a[href],summary,select,[role=button],input[type=checkbox],input[type=radio],input[type=color]', what = e => { const b = e.target.closest && e.target.closest(WHAT); return b && !b.disabled && b.getAttribute('aria-disabled') !== 'true' ? b : null; };
  document.addEventListener('click', e => {
    const b = what(e); if (!b || b.closest('[data-t]')) return; // the tour has its own
    AL.click(b.getAttribute('role') === 'switch' ? (b.getAttribute('aria-checked') === 'true' ? 'off' : 'on') : b.matches('#nav a') ? 'page' : 'tap');
  }, true);
  // Only when the hand moves: a page that scrolls or changes under a resting mouse stays silent.
  let over = null, at = 0, x = -1, y = -1;
  document.addEventListener('pointermove', e => {
    if (e.pointerType !== 'mouse' || (e.clientX === x && e.clientY === y)) return; x = e.clientX; y = e.clientY;
    const b = what(e); if (b === over) return; over = b;
    if (!b || e.buttons || performance.now() - at < 70) return;
    at = performance.now(); AL.click('hover');
  }, { passive: true });
})();
