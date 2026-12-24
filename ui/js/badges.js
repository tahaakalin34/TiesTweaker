/* Rozetler. The rim is the frame ruler: sixty lines that light up as the goal comes closer. */
(function () {
  const { $, esc } = AL;
  const ART = {
    clip: 'M5 8h10v8H5zM15 11l4-2v6l-4-2', hours: 'M7 5h10M7 19h10M8 5v3l4 4 4-4V5M8 19v-3l4-4 4 4v3', days: 'M5 7h14v12H5zM5 11h14M9 4v4M15 4v4', games: 'M12 4v16M4 12h16M7 7l10 10M17 7L7 17',
    proof: 'M5 19h14M8 19v-6M12 19V6M16 19v-9', trial: 'M10 4v6l-5 9h14l-5-9V4M8 4h8M8 15h8', cool: 'M12 4v16M5 8l14 8M19 8L5 16', theme: 'M5 19l9-9M13 6l5 5M12 7l3-3 5 5-3 3z', share: 'M12 16V4M8 8l4-4 4 4M5 13v6h14v-6', likes: 'M12 19l-7-7V7h4l3 3 3-3h4v5z'
  };
  AL.medal = (family, tier, share) => `<svg class="medal medal--${tier}${share >= 1 ? ' won' : ''}" viewBox="0 0 64 64" aria-hidden="true"><g class="rim">${Array.from({ length: 60 }, (_, i) => `<path${i < Math.floor(share * 60 + 1e-6) ? ' class="lit"' : ''} transform="rotate(${i * 6} 32 32)" d="M32 ${i % 5 ? 4 : 2}V8"/>`).join('')}</g><path class="glyph" transform="translate(12.800 12.800) scale(1.600)" d="${ART[family] || ART.proof}"/></svg>`;
  const TIER = { bronze: T('Bronz'), silver: T('Gümüş'), gold: T('Altın') };
  AL.pages.badges = async main => {
    const all = await AL.invoke('badges'), won = all.filter(b => b.at), families = [...new Set(all.map(b => b.family))];
    main.innerHTML = `<h1>${T`Rozetler`}</h1><p class="intro">${T`${won.length ? T`${all.length} rozetten ${won.length} tanesi sende.` : T('Kullandıkça gelir.')} Gün kaçırmanın cezası yok, ayar sayısı da rozet kazandırmaz.`}</p>
      <ul class="medals">${families.map(f => { const t = all.filter(b => b.family === f), next = t.find(b => !b.at) || t[2], has = t.filter(b => b.at).pop();
        return `<li data-id="${f}">${AL.medal(f, (next.at ? next : has || next).tier, next.have / next.goal)}<div><h2>${esc(next.title)}</h2><p>${next.at ? T('Hepsini topladın.') : esc(next.what)}</p>${next.at ? '' : `<p class="muted">${AL.num(next.have)} / ${AL.num(next.goal)}</p>`}<p class="tiers">${t.map(b => `<span class="tier tier--${b.tier}${b.at ? ' won' : ''}" title="${esc(b.what)}${b.at ? `, ${new Date(b.at).toLocaleDateString(LANG.locale)}` : ''}">${TIER[b.tier]}</span>`).join('')}</p></div></li>`; }).join('')}</ul>`;
  };
  // One card at a time, and only for the best of what came together.
  const line = []; let busy = false;
  async function show() {
    if (busy) return; busy = true;
    while (line.length) {
      const b = line.shift(), c = document.createElement('aside'); c.className = 'offer won-card'; c.setAttribute('role', 'status');
      c.innerHTML = `${AL.medal(b.family, b.tier, 1)}<div><p class="muted">${T`Yeni rozet, ${LANG.low(TIER[b.tier])}`}</p><h2>${esc(b.title)}</h2><p>${esc(b.what)}</p></div>`;
      c.addEventListener('click', () => { location.hash = '#badges'; c.remove(); });
      document.body.append(c); AL.click('open');
      await new Promise(r => setTimeout(r, 5200)); c.classList.add('gone'); await new Promise(r => setTimeout(r, AL.reduce ? 0 : 320)); c.remove();
    }
    busy = false;
  }
  AL.on('badge', b => { const i = line.findIndex(x => x.family === b.family); if (i >= 0) line[i] = b; else line.push(b); show(); if (location.hash === '#badges') AL.route(); });
})();
