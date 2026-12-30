/* components.js — comportements du design system (aucune dépendance).
   Marqueurs HTML attendus : voir DESIGN_SYSTEM.md §14. API publique : window.DS */
(() => {
  const $ = (s, r = document) => r.querySelector(s), $$ = (s, r = document) => [...r.querySelectorAll(s)];
  const R = document.documentElement, DARK_INK = '#15101d';
  const state = { hue: 268 };

  /* ---------- Couleur ---------- */
  const lum = x => { const c = [1, 3, 5].map(i => { const v = parseInt(x.slice(i, i + 2), 16) / 255; return v <= .03928 ? v / 12.92 : Math.pow((v + .055) / 1.055, 2.4); }); return .2126 * c[0] + .7152 * c[1] + .0722 * c[2]; };
  const onAccent = x => { const l = lum(x); return 1.05 / (l + .05) > (l + .05) / (lum(DARK_INK) + .05) ? '#ffffff' : DARK_INK; };
  const hslHex = (h, s, l) => { s /= 100; l /= 100; const k = n => (n + h / 30) % 12, a = s * Math.min(l, 1 - l), f = n => l - a * Math.max(-1, Math.min(k(n) - 3, Math.min(9 - k(n), 1))); return '#' + [f(0), f(8), f(4)].map(v => Math.round(v * 255).toString(16).padStart(2, '0')).join(''); };
  const toHsl = x => { const r = parseInt(x.slice(1, 3), 16) / 255, g = parseInt(x.slice(3, 5), 16) / 255, b = parseInt(x.slice(5, 7), 16) / 255, M = Math.max(r, g, b), m = Math.min(r, g, b), d = M - m, l = (M + m) / 2; let h = 0; if (d) { h = M == r ? ((g - b) / d) % 6 : M == g ? (b - r) / d + 2 : (r - g) / d + 4; h = Math.round(h * 60); if (h < 0) h += 360; } return [h, Math.round((d ? d / (1 - Math.abs(2 * l - 1)) : 0) * 100), Math.round(l * 100)]; };
  const cur = v => { const e = document.createElement('i'); e.style.color = 'var(' + v + ')'; document.body.append(e); const m = getComputedStyle(e).color.match(/[\d.]+/g); e.remove(); return '#' + m.slice(0, 3).map(x => Math.round(x).toString(16).padStart(2, '0')).join(''); };
  const OVERRIDES = ['--accent', '--accent-2', '--accent-3', '--accent-soft', '--text-on-accent'];
  const clearOverrides = () => OVERRIDES.forEach(k => R.style.removeProperty(k));
  const isCustom = () => !!R.style.getPropertyValue('--accent');

  /* Couleurs d'état : la teinte se décale si elle est à moins de 20° de l'accent, dans la plage qui garde son sens */
  const STATE_BASE = { error: 4, success: 146, warning: 34 }, STATE_RANGE = { error: [-10, 14], success: [120, 165], warning: [20, 50] }, MIN_GAP = 20;
  const norm = h => ((h % 360) + 360) % 360, hueGap = (a, b) => { const d = Math.abs(norm(a) - norm(b)); return d > 180 ? 360 - d : d; };
  function applyStates() {
    Object.keys(STATE_BASE).forEach(s => {
      const base = STATE_BASE[s]; let h = base;
      if (hueGap(base, state.hue) < MIN_GAP) {
        let best = -1; const [a, b] = STATE_RANGE[s];
        for (let x = a; x <= b; x++) { const g = hueGap(x, state.hue); if (g > best || (g === best && Math.abs(x - base) < Math.abs(h - base))) { best = g; h = x; } }
      }
      R.style.setProperty('--state-' + s + '-hue', norm(h));
    });
  }

  /* [reco] Le texte posé sur l'accent est choisi selon le meilleur contraste (WCAG), y compris pour les teintes prédéfinies. */
  function applyOnAccent() {
    if (isCustom()) return;
    const L = parseFloat(getComputedStyle(R).getPropertyValue('--accent-lightness'));
    R.style.setProperty('--text-on-accent', onAccent(hslHex(state.hue, 78, L)));
  }
  const syncInputs = () => setTimeout(() => $$('.color-input').forEach(i => {
    i.value = cur(i.dataset.token);
    const h = i.closest('.chip')?.querySelector('.hx'); if (h) h.textContent = i.value.toUpperCase();
  }), 520);

  /* ---------- Transition de thème / style ---------- */
  const reduced = () => R.dataset.motion === 'reduced';
  const swap = f => {
    if (reduced()) { f(); return; }
    R.classList.add('theme-transition'); f(); clearTimeout(swap.t);
    swap.t = setTimeout(() => { R.classList.remove('theme-transition'); pills(); tabBar(); }, 450);
  };

  /* ---------- Rectangle qui glisse (menu, segmentés, pastilles) ---------- */
  function pill(box) {
    const t = $('.is-active', box), p0 = $('.pill', box);
    if (!t) { if (p0) p0.style.opacity = 0; return; }
    if (!t.offsetWidth) return;
    let p = p0; const fresh = !p;
    if (fresh) { p = document.createElement('i'); p.className = 'pill'; p.style.transition = 'none'; box.prepend(p); }
    Object.assign(p.style, { opacity: '', left: t.offsetLeft + 'px', top: t.offsetTop + 'px', width: t.offsetWidth + 'px', height: t.offsetHeight + 'px' });
    if (fresh) { p.offsetWidth; p.style.transition = ''; }
  }
  /* Attributs ARIA dérivés de l'état visuel (appelé à chaque changement via pills) */
  const syncAria = () => {
    $$('.swatch,.segmented button').forEach(b => b.setAttribute('aria-pressed', b.classList.contains('is-active')));
    $$('.nav-item').forEach(b => b.classList.contains('is-active') ? b.setAttribute('aria-current', 'page') : b.removeAttribute('aria-current'));
    $$('.tab').forEach(b => b.setAttribute('aria-selected', b.classList.contains('is-active')));
    $$('[data-view-panel]').forEach(p => p.setAttribute('role', 'tabpanel'));
  };
  const pills = () => { syncAria(); $$('.nav,.segmented,.swatches').forEach(pill); };
  const tabBar = () => { $$('.tabs').forEach(tabs => { const t = $('.tab.is-active', tabs), b = $('.tab-indicator', tabs); if (t && b && t.offsetWidth) { b.style.left = t.offsetLeft + 'px'; b.style.width = t.offsetWidth + 'px'; } }); };

  /* ---------- Onglets : apparition en cascade ---------- */
  function showTab(tabs, id) {
    $$('.tab', tabs).forEach(t => t.classList.toggle('is-active', t.dataset.view === id));
    $$('[data-view-panel]').forEach(p => { const on = p.dataset.viewPanel === id; p.hidden = !on; if (on) $$('.stagger', p).forEach((e, i) => e.style.setProperty('--stagger-index', i)); });
    tabBar(); pills();
  }

  /* ---------- API publique ---------- */
  const mark = (attr, val) => $$('[' + attr + ']').forEach(b => b.classList.toggle('is-active', b.getAttribute(attr) === val));
  const DS = {
    setTheme(t) { swap(() => { R.dataset.theme = t; mark('data-theme-set', t); applyOnAccent(); pills(); }); syncInputs(); },
    setStyle(s) { swap(() => { R.dataset.style = s; mark('data-style-set', s); pills(); tabBar(); }); },
    setHue(h) { const go = () => { clearOverrides(); state.hue = +h; R.style.setProperty('--accent-hue', h); applyStates(); $$('.swatch').forEach(b => b.classList.toggle('is-active', b.dataset.hue == h)); applyOnAccent(); pills(); }; isCustom() ? swap(go) : go(); syncInputs(); },
    setAccent(hex) {
      const [h, s, l] = toHsl(hex), S = R.style; state.hue = h; applyStates();
      S.setProperty('--accent-hue', h); S.setProperty('--accent', hex);
      S.setProperty('--accent-2', `hsl(${(h + 34) % 360} ${s}% ${l}%)`); S.setProperty('--accent-3', `hsl(${(h + 326) % 360} ${s}% ${l}%)`);
      S.setProperty('--accent-soft', `hsl(${h} ${s}% ${l}% / .16)`); S.setProperty('--text-on-accent', onAccent(hex));
      $$('.swatch').forEach(b => b.classList.remove('is-active')); pills(); syncInputs();
    },
    resetPalette() { swap(() => { clearOverrides(); applyOnAccent(); }); syncInputs(); },
    setMotion(reducedOn) { reducedOn ? R.dataset.motion = 'reduced' : delete R.dataset.motion; },
  };

  /* ---------- Initialisation ---------- */
  function init() {
    R.dataset.theme = R.dataset.theme || 'dark'; R.dataset.style = R.dataset.style || 'graphite';
    state.hue = parseFloat(getComputedStyle(R).getPropertyValue('--accent-hue')) || 268;
    $$('.swatch').forEach(b => { b.style.background = `hsl(${b.dataset.hue} 72% 62%)`; b.onclick = () => DS.setHue(b.dataset.hue); });
    $$('[data-theme-set]').forEach(b => b.onclick = () => DS.setTheme(b.dataset.themeSet));
    $$('[data-style-set]').forEach(b => b.onclick = () => DS.setStyle(b.dataset.styleSet));
    $$('[data-reset-palette]').forEach(b => b.onclick = DS.resetPalette);
    $$('.color-input').forEach(i => i.oninput = () => {
      if (i.dataset.token === '--accent') DS.setAccent(i.value); else { R.style.setProperty(i.dataset.token, i.value); syncInputs(); }
    });
    $$('.switch').forEach(s => s.onclick = () => { s.classList.toggle('is-active'); s.setAttribute('aria-checked', s.classList.contains('is-active')); });
    $$('.nav').forEach(n => $$('.nav-item', n).forEach(x => x.onclick = () => { $$('.nav-item', n).forEach(y => y.classList.toggle('is-active', y === x)); pills(); }));
    $$('.tabs').forEach(tabs => $$('.tab', tabs).forEach(t => t.onclick = () => showTab(tabs, t.dataset.view)));
    const first = $('.tabs .tab.is-active'); if (first) showTab(first.closest('.tabs'), first.dataset.view);

    /* Infobulle : apparaît après --tooltip-delay d'immobilité (et au focus clavier [reco]) */
    const tip = $('.tooltip'); let tm;
    const place = e => { tip.textContent = e.dataset.tip; const r = e.getBoundingClientRect(), w = tip.offsetWidth; tip.style.left = Math.max(8, Math.min(innerWidth - w - 8, r.left + r.width / 2 - w / 2)) + 'px'; tip.style.top = (r.bottom + 8) + 'px'; tip.classList.add('is-active'); };
    const hide = () => { clearTimeout(tm); tip.classList.remove('is-active'); };
    $$('[data-tip]').forEach(e => {
      e.addEventListener('mouseenter', () => { tm = setTimeout(() => place(e), parseFloat(getComputedStyle(R).getPropertyValue('--tooltip-delay')) || 1500); });
      e.addEventListener('mouseleave', hide); e.addEventListener('mousedown', hide); e.addEventListener('blur', hide);
      e.addEventListener('focus', () => { if (e.matches(':focus-visible')) place(e); });
    });
    pills(); tabBar(); mark('data-theme-set', R.dataset.theme); mark('data-style-set', R.dataset.style); applyOnAccent(); applyStates(); syncInputs();
    $$('.swatch').forEach(b => b.classList.toggle('is-active', b.dataset.hue == state.hue)); pills();
    addEventListener('resize', () => { tabBar(); pills(); });
    if (document.fonts) document.fonts.ready.then(() => { tabBar(); pills(); });
  }
  window.DS = DS;
  document.readyState === 'loading' ? document.addEventListener('DOMContentLoaded', init) : init();
})();
