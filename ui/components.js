/* components.js : comportements de la signature, sans dépendance. API publique : window.DS
   Marqueurs HTML attendus : references/design-system.md, section 14. */
(() => {
  const $ = (s, r = document) => r.querySelector(s), $$ = (s, r = document) => [...r.querySelectorAll(s)];
  const R = document.documentElement, DARK_INK = '#15101d', GLIDE = 'cubic-bezier(.2,.8,.2,1)';
  const emit = (key, value) => R.dispatchEvent(new CustomEvent('ds:change', { detail: { key, value } }));   // l'app écoute pour enregistrer le choix

  /* ---------- Couleur ---------- */
  let canvas;
  /* Ramène n'importe quelle couleur CSS (hsl, color-mix, couleur relative) à [r, v, b] en la peignant sur un pixel */
  function rgb(token) {
    canvas = canvas || document.createElement('canvas').getContext('2d', { willReadFrequently: true });
    const e = document.createElement('i'); e.style.transition = 'none'; e.style.color = `var(${token})`; document.body.append(e);
    canvas.clearRect(0, 0, 1, 1); canvas.fillStyle = getComputedStyle(e).color; e.remove(); canvas.fillRect(0, 0, 1, 1);
    return [...canvas.getImageData(0, 0, 1, 1).data].slice(0, 3);
  }
  const hex = c => '#' + c.map(v => v.toString(16).padStart(2, '0')).join('');
  const parse = h => [1, 3, 5].map(i => parseInt(h.slice(i, i + 2), 16));
  const lum = c => { const [r, g, b] = c.map(v => { v /= 255; return v <= .04045 ? v / 12.92 : ((v + .055) / 1.055) ** 2.4; }); return .2126 * r + .7152 * g + .0722 * b; };
  const contrast = (a, b) => { const x = lum(a), y = lum(b); return (Math.max(x, y) + .05) / (Math.min(x, y) + .05); };
  const hueOf = ([r, g, b]) => { const M = Math.max(r, g, b), d = M - Math.min(r, g, b); if (!d) return null; return ((M === r ? (g - b) / d % 6 : M === g ? (b - r) / d + 2 : (r - g) / d + 4) * 60 + 360) % 360; };

  /* États : une teinte à moins de 20° de l'accent se décale, dans la plage qui garde son sens */
  const STATES = { error: [4, -10, 14], success: [146, 120, 165], warning: [34, 20, 50] };
  const gap = (a, b) => { const d = Math.abs(((a - b) % 360 + 360) % 360); return d > 180 ? 360 - d : d; };
  function shiftStates(h) {
    for (const [name, [base, min, max]] of Object.entries(STATES)) {
      let best = base; if (h !== null && gap(base, h) < 20) for (let x = min; x <= max; x++) { const g = gap(x, h), b = gap(best, h); if (g > b || (g === b && Math.abs(x - base) < Math.abs(best - base))) best = x; }
      R.style.setProperty(`--state-${name}-hue`, (best + 360) % 360);
    }
  }
  /* L'accent reste exact sur les aplats. Sur les icônes et les traits, il glisse vers la couleur du texte jusqu'à un contraste de 3. */
  function refineAccent() {
    const a = rgb('--accent'), t = rgb('--text-primary'), backs = ['--surface-window', '--surface-pane', '--surface-card', '--surface-card-nested'].map(rgb);
    let ink = a; for (let k = 0; k <= 1 && backs.some(b => contrast(ink, b) < 3); k += .05) ink = a.map((v, i) => Math.round(v + (t[i] - v) * k));
    let best = ['#ffffff', DARK_INK].sort((x, y) => contrast(a, parse(y)) - contrast(a, parse(x)))[0];
    if (contrast(a, parse(best)) < 4.5) best = '#000000';   // gris moyens : seul le noir pur atteint 4,5
    R.style.setProperty('--accent-ink', hex(ink));
    R.style.setProperty('--text-on-accent', best);
    shiftStates(hueOf(a));
    const now = hex(a);
    $$('.swatch[data-accent]').forEach(b => b.classList.toggle('is-active', b.dataset.accent.toLowerCase() === now));
    $$('.color-input').forEach(i => { const c = hex(rgb(i.dataset.token || '--accent')); i.value = c; const x = $('.hx', i.closest('.chip') || i.parentElement); if (x) x.textContent = c.toUpperCase(); });
    pills();
  }

  /* ---------- Mouvement : tout passe par animate(), rien ne bouge si les animations sont coupées ---------- */
  const moving = () => R.dataset.motion !== 'reduced';
  const animate = (e, frames, duration = 240, options = {}) => moving() && e ? e.animate(frames, { duration, easing: GLIDE, fill: 'backwards', ...options }) : null;
  /* Exécute f à la fin de l'animation, ou tout de suite s'il n'y en a pas */
  const after = (animation, f) => animation ? animation.finished.then(f, f) : f();
  const ENTER = '.page-header,.tile,.card,.list li,.data-table tbody tr,[data-enter]';
  /* Apparition en cascade, dans l'ordre de lecture. dx : sens de la navigation (positif, on avance) */
  const enter = (zone, dx = 0) => zone && $$(ENTER, zone).filter(e => e.offsetParent).slice(0, 22).forEach((e, i) => animate(e, [{ opacity: 0, transform: `translate(${dx}px, ${dx ? 0 : 10}px)` }, {}], 260, { delay: i * 18 }));
  const swap = f => {
    if (!moving()) { f(); return; }
    R.classList.add('theme-transition'); f(); clearTimeout(swap.t);
    swap.t = setTimeout(() => R.classList.remove('theme-transition'), 450);
  };

  /* ---------- Pastille qui glisse et onglets ---------- */
  function pill(box) {
    const t = $('.is-active', box), old = $('.pill', box);
    if (!t) { if (old) old.style.opacity = 0; return; }
    if (!t.offsetWidth) return;
    const p = old || document.createElement('i');
    if (!old) { p.className = 'pill'; p.style.transition = 'none'; box.prepend(p); }
    Object.assign(p.style, { opacity: '', left: t.offsetLeft + 'px', top: t.offsetTop + 'px', width: t.offsetWidth + 'px', height: t.offsetHeight + 'px' });
    if (!old) { p.offsetWidth; p.style.transition = ''; }
  }
  function pills() {
    $$('.swatch,.segmented button').forEach(b => b.setAttribute('aria-pressed', b.classList.contains('is-active')));
    $$('.nav-item').forEach(b => b.classList.contains('is-active') ? b.setAttribute('aria-current', 'page') : b.removeAttribute('aria-current'));
    $$('.nav,.segmented,.swatches').forEach(pill);
    $$('.tabs').forEach(tabs => { const t = $('.tab.is-active', tabs), b = $('.tab-indicator', tabs); if (t && b && t.offsetWidth) Object.assign(b.style, { left: t.offsetLeft + 'px', width: t.offsetWidth + 'px' }); });
  }
  function showTab(tabs, id) {
    const ids = $$('.tab', tabs).map(t => t.dataset.view);
    $$('.tab', tabs).forEach(t => { const on = t.dataset.view === id; t.classList.toggle('is-active', on); t.setAttribute('aria-selected', on); t.tabIndex = on ? 0 : -1; });
    $$('[data-view-panel]').filter(p => ids.includes(p.dataset.viewPanel)).forEach(p => { const on = p.dataset.viewPanel === id; p.setAttribute('role', 'tabpanel'); p.hidden = !on; if (on) $$('.stagger', p).forEach((e, i) => e.style.setProperty('--stagger-index', i)); });
    pills();
  }
  /* Pages : [data-goto="id"] affiche [data-page="id"] */
  function showPage(id) {
    $$('[data-page]').forEach(p => { p.hidden = p.dataset.page !== id; });
    $$('.nav-item[data-goto]').forEach(b => b.classList.toggle('is-active', b.dataset.goto === id));
    const page = $(`[data-page="${CSS.escape(id)}"]`), pane = page && page.closest('.pane'); if (pane) pane.scrollTop = 0;
    pills(); enter(page); emit('page', id);
  }

  /* ---------- Capsule ---------- */
  /* Met à jour sur place : garde le focus et le survol, laisse les transitions jouer */
  function patch(a, b) {
    [...b.childNodes].forEach((n, i) => {
      const o = a.childNodes[i];
      if (!o) { a.append(n.cloneNode(true)); return; }
      if (o.nodeName !== n.nodeName) { o.replaceWith(n.cloneNode(true)); return; }
      if (n.nodeType !== 1) { if (o.data !== n.data) o.data = n.data; return; }
      [...o.attributes].forEach(x => { if (!n.hasAttribute(x.name) && !['style', 'aria-description'].includes(x.name)) o.removeAttribute(x.name); });
      [...n.attributes].forEach(x => { if (o.getAttribute(x.name) !== x.value) o.setAttribute(x.name, x.value); });
      if (n.dataset && n.dataset.tip) o.setAttribute('aria-description', n.dataset.tip);
      patch(o, n);
    });
    while (a.childNodes.length > b.childNodes.length) a.lastChild.remove();
  }
  /* DS.capsule(élément, rôle, contenu) : même rôle, mise à jour discrète ; nouveau rôle, le contenu change en fondu.
     contenu : fragment DOM, ou chaîne HTML écrite par l'app. Échapper toute donnée venue de l'extérieur. */
  function capsule(el, role, content) {
    let next = content; if (typeof content === 'string') { const t = document.createElement('template'); t.innerHTML = content; next = t.content; }
    const glyph = () => $('.round use', el)?.getAttribute('href'), before = glyph(), focus = el.contains(document.activeElement);
    if (el.dataset.role !== role) {
      el.replaceChildren(next.cloneNode(true)); el.dataset.role = role;
      animate($('.capsule-context', el), [{ opacity: 0, transform: 'translateY(8px)' }, {}], 220);
      animate($('.capsule-tools', el), [{ opacity: 0, transform: 'translateY(8px)' }, {}], 220, { delay: 40 });
      if (focus) $('.round', el)?.focus({ preventScroll: true });
    } else patch(el, next);
    if (before && before !== glyph()) animate($('.round .icon', el), [{ opacity: 0, transform: 'scale(.55)' }, {}], 180);
  }

  /* ---------- Poignée du menu : souris, doigt, flèches du clavier, double-clic pour revenir ---------- */
  function resizer(h) {
    const px = t => parseFloat(getComputedStyle(R).getPropertyValue(t));
    const set = w => { w = Math.round(Math.max(px('--sidebar-w-min'), Math.min(px('--sidebar-w-max'), w))); R.style.setProperty('--sidebar-w', w + 'px'); h.setAttribute('aria-valuenow', w); pills(); emit('sidebar', w); };
    h.setAttribute('role', 'separator'); h.setAttribute('aria-orientation', 'vertical'); h.setAttribute('aria-valuemin', px('--sidebar-w-min')); h.setAttribute('aria-valuemax', px('--sidebar-w-max')); h.setAttribute('aria-valuenow', px('--sidebar-w'));
    h.addEventListener('pointerdown', e => { h.setPointerCapture(e.pointerId); h.classList.add('is-dragging'); });
    h.addEventListener('pointermove', e => { if (h.classList.contains('is-dragging')) set(e.clientX - h.parentElement.getBoundingClientRect().left); });
    ['pointerup', 'pointercancel'].forEach(n => h.addEventListener(n, () => h.classList.remove('is-dragging')));
    h.addEventListener('dblclick', () => { R.style.removeProperty('--sidebar-w'); pills(); emit('sidebar', null); });
    h.addEventListener('keydown', e => { const d = { ArrowLeft: -16, ArrowRight: 16 }[e.key]; if (d) { e.preventDefault(); set(h.parentElement.offsetWidth + d); } });
  }

  /* ---------- API publique ---------- */
  const mark = (attr, val) => $$(`[${attr}]`).forEach(b => b.classList.toggle('is-active', b.getAttribute(attr) === val));
  const axis = (name, value) => { swap(() => { R.dataset[name] = value; mark(`data-${name}-set`, value); refineAccent(); }); emit(name, value); };
  const DS = {
    setTheme: v => axis('theme', v), setSurface: v => axis('surface', v), setDensity: v => axis('density', v), setNav: v => axis('nav', v),
    setAccent(value) { if (!/^#[0-9a-f]{6}$/i.test(value)) throw new TypeError('Accent attendu au format #rrggbb'); ['--accent-2', '--accent-3'].forEach(t => R.style.removeProperty(t)); R.style.setProperty('--accent', value); refineAccent(); emit('accent', value); },
    resetAccent() { ['--accent', '--accent-2', '--accent-3'].forEach(t => R.style.removeProperty(t)); refineAccent(); emit('accent', null); },
    setMotion(on) { R.dataset.motion = on ? 'full' : 'reduced'; if (!on) document.getAnimations().forEach(a => a.effect.getComputedTiming().endTime !== Infinity && a.finish()); emit('motion', on); },   // réglage de l'app, jamais déduit du système
    showPage, enter, animate, after, capsule, refresh: pills,
  };

  /* ---------- Infobulle : survol immobile, focus clavier, appui long ; Échap la ferme ---------- */
  function tooltips() {
    let tip = $('.tooltip'); if (!tip) { tip = document.createElement('div'); tip.className = 'tooltip'; tip.setAttribute('role', 'tooltip'); document.body.append(tip); }
    let timer, press, touching = false; const tipOf = n => n.closest && n.closest('[data-tip]');
    const delay = () => parseFloat(getComputedStyle(R).getPropertyValue('--tooltip-delay')) || 1500;
    const place = e => { if (!e.isConnected) return; tip.textContent = e.dataset.tip; const r = e.getBoundingClientRect(), w = tip.offsetWidth, h = tip.offsetHeight; tip.style.left = Math.max(8, Math.min(innerWidth - w - 8, r.left + r.width / 2 - w / 2)) + 'px'; tip.style.top = (r.bottom + 8 + h > innerHeight ? r.top - h - 8 : r.bottom + 8) + 'px'; tip.classList.add('is-active'); };
    const hide = () => { clearTimeout(timer); clearTimeout(press); tip.classList.remove('is-active'); };
    document.addEventListener('mouseover', ev => { const e = tipOf(ev.target); if (e && !e.contains(ev.relatedTarget)) { clearTimeout(timer); timer = setTimeout(() => place(e), delay()); } });
    document.addEventListener('mouseout', ev => { const e = tipOf(ev.target); if (e && !e.contains(ev.relatedTarget)) hide(); });
    document.addEventListener('mousedown', hide); document.addEventListener('focusout', hide);
    document.addEventListener('focusin', ev => { if (ev.target.matches && ev.target.matches('[data-tip]:focus-visible')) place(ev.target); });
    document.addEventListener('keydown', ev => { if (ev.key === 'Escape') hide(); }, true);
    document.addEventListener('touchstart', ev => { const e = tipOf(ev.target); if (!e) return; touching = true; press = setTimeout(() => { place(e); timer = setTimeout(hide, 3000); }, 500); }, { passive: true });
    ['touchend', 'touchmove', 'touchcancel'].forEach(n => document.addEventListener(n, () => { clearTimeout(press); setTimeout(() => { touching = false; }, 800); }, { passive: true }));
    document.addEventListener('contextmenu', ev => { if (touching && tipOf(ev.target)) ev.preventDefault(); });
    const describe = root => $$('[data-tip]', root).forEach(e => e.setAttribute('aria-description', e.dataset.tip)); describe(document);
    new MutationObserver(list => list.forEach(rec => rec.addedNodes.forEach(n => { if (n.nodeType === 1) { if (n.dataset && n.dataset.tip) n.setAttribute('aria-description', n.dataset.tip); describe(n); } }))).observe(document.body, { childList: true, subtree: true });
  }

  /* ---------- Initialisation ---------- */
  function init() {
    Object.entries({ theme: 'dark', surface: 'chalk', density: 'medium', nav: 'side', motion: 'full' }).forEach(([k, v]) => { R.dataset[k] = R.dataset[k] || v; });
    ['theme', 'surface', 'density', 'nav'].forEach(k => mark(`data-${k}-set`, R.dataset[k]));
    $$('.swatch[data-accent]').forEach(b => { b.style.background = b.dataset.accent; });
    document.addEventListener('click', ev => {
      const t = ev.target.closest && ev.target.closest('button,[data-goto]'); if (!t || t.disabled) return; const d = t.dataset;
      if (d.themeSet) DS.setTheme(d.themeSet); if (d.surfaceSet) DS.setSurface(d.surfaceSet); if (d.densitySet) DS.setDensity(d.densitySet); if (d.navSet) DS.setNav(d.navSet);
      if ('themeToggle' in d) DS.setTheme(R.dataset.theme === 'dark' ? 'light' : 'dark');
      if (t.matches('.swatch') && d.accent) DS.setAccent(d.accent); if ('resetAccent' in d) DS.resetAccent();
      if (d.goto) showPage(d.goto); else if (t.matches('.nav-item')) { $$('.nav-item', t.closest('.nav')).forEach(x => x.classList.toggle('is-active', x === t)); pills(); }
      if (t.matches('.tab')) showTab(t.closest('.tabs'), d.view);
      if (t.matches('.switch')) { const on = !t.classList.contains('is-active'); t.classList.toggle('is-active', on); t.setAttribute('aria-checked', on); t.dispatchEvent(new CustomEvent('ds:switch', { bubbles: true, detail: { on } })); }
    });
    document.addEventListener('keydown', ev => {   // flèches dans les onglets
      const t = ev.target.closest && ev.target.closest('.tab'), d = { ArrowLeft: -1, ArrowRight: 1 }[ev.key]; if (!t || !d) return;
      const all = $$('.tab', t.closest('.tabs')), n = all[(all.indexOf(t) + d + all.length) % all.length]; ev.preventDefault(); showTab(t.closest('.tabs'), n.dataset.view); n.focus();
    });
    document.addEventListener('input', ev => { const i = ev.target; if (!i.matches || !i.matches('.color-input')) return; const t = i.dataset.token || '--accent'; if (t === '--accent') DS.setAccent(i.value); else { R.style.setProperty(t, i.value); refineAccent(); } });
    $$('.tabs').forEach(tabs => { const a = $('.tab.is-active', tabs) || $('.tab', tabs); if (a) showTab(tabs, a.dataset.view); });
    $$('.resizer').forEach(resizer); tooltips(); refineAccent();
    addEventListener('resize', pills);
    if (document.fonts) document.fonts.ready.then(pills);
  }
  window.DS = DS;
  document.readyState === 'loading' ? document.addEventListener('DOMContentLoaded', init) : init();
})();
