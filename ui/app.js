// Point d’entrée : navigation, chargement de l’état et enregistrement des réglages.
import { el, icon } from './components/dom.js';
import { banner, loading } from './components/states.js';
import { faultBanner, faultPage } from './components/faults.js';
import { setLanguage, t } from './i18n.js';
import home from './views/home.js';
import { images, videos } from './views/library.js';
import music, { currentTab, showTab } from './views/music.js';
import { byMouse, restoreFocus } from './components/focus.js';
import { createCapsule } from './components/capsule.js';
import { createDock } from './components/dock.js';
import albums from './views/albums.js';
import { favorites, recent, search } from './views/collections.js';
import duplicates from './views/duplicates.js';
import media from './views/media.js';
import { backButton, isFullscreen, setFullscreen } from './components/player.js';
import { closeMenu } from './components/menu.js';
import { connect } from './components/spectrum.js';
import { stopExcerpt } from './components/excerpt.js';
import { toast } from './components/toast.js';
import viewer from './views/viewer.js';
import editor from './views/editor.js';
import printing from './views/print.js';
import { isDialogOpen } from './components/dialog.js';
import slideshow from './views/slideshow.js';
import { currentFolder, showFolder } from './views/albums.js';
import { buildSettings, fillSettings, showIntegration } from './views/settings.js';

const settingsView = { id: 'settings', icon: 'sliders' };
const VIEWS = [home, images, videos, music, albums, duplicates, favorites, recent, search, settingsView];

const $ = (id) => document.getElementById(id);
const invoke = (command, args) => window.__TAURI__.core.invoke(command, args);

let state = null;
let index = null;
let current = home;
// Écrans quittés, du plus ancien au plus récent : la flèche de retour les reprend.
const past = [];
const PAST = 50;
// Fiche ouverte par-dessus la vue courante : { id, album } ou null.
let detail = null;
// Retouche ou impression d’une image : { kind, id, modified } ou null.
let tool = null;

// Visionneuse : { list, index, album } ; diaporama : { folder, name, slides }.
let viewing = null;
let show = null;
// Ce que l’écran affiché doit libérer en partant, et ses touches.
let leaving = [];
let keys = null;
// Change à chaque écran : une réponse tardive ne touche ni l’en-tête ni la Capsule du suivant.
let generation = 0;
// Vrai quand l’écran occupe la Capsule ; sinon elle montre la lecture en cours.
let held = false;
let capsule = null;
// Entrée en cascade à jouer dès que le contenu arrive ; vignette à retrouver en quittant la visionneuse.
let entering = false;
let returning = null;

/** Moment où la pochette d’un fichier a été choisie, s’il en a une. */
const artwork = (id) => index?.artworks?.[id];
// Une pochette changée est une autre image : son moment complète l’adresse.
const thumb = (id, size, version) => window.__TAURI__.core.convertFileSrc(`${id}-${size}-${version}${artwork(id) ?? ''}`, 'thumb');
const source = (id, version) => window.__TAURI__.core.convertFileSrc(`${id}-${version}`, 'media');
const context = () => {
  const mine = generation;
  const live = (action) => (...args) => (mine === generation ? action(...args) : undefined);
  return {
    state, index, navigate, invoke, actions, thumb, artwork, source, detail, openMedia, goBack,
    markOpened, viewer: viewing, openViewer, showItem, openAlbum, dropItem, forget, updateItem, refreshState,
    slideshow: show, openSlideshow, runSlideshow, playFrom, closeSlideshow,
    player: dock,
    tool, openTool,
    rerender: refresh,
    isCurrent: () => mine === generation,
    header: live(setHeader),
    capsule: live((role, parts, on) => { held = true; capsule.show(role, parts, on); }),
    releaseCapsule: live(() => { const was = held; held = false; dock?.draw(was); }),
    onLeave: (fn) => leaving.push(fn),
    onKey: live((fn) => { keys = fn; }),
  };
};

/** En-tête de l’écran : un nom, une ligne et une ou deux commandes. */
function setHeader({ title, subtitle, actions: commands } = {}) {
  if (title !== undefined) $('title').textContent = title;
  if (subtitle !== undefined) $('subtitle').textContent = subtitle;
  if (commands) $('header-actions').replaceChildren(...commands.filter(Boolean));
}

/** L’écran à montrer : la fiche passe devant la visionneuse, qui passe devant la vue. */
const screen = () => (tool && (tool.kind === 'print' ? printing : editor)) || (detail && media) || (viewing && viewer) || (show && slideshow) || current;

function leave() {
  closeMenu(false);
  stopExcerpt();
  leaving.forEach((fn) => fn());
  leaving = [];
  keys = null;
  generation += 1;
  held = false;
}

function refresh() {
  $('banner').replaceChildren();
  render();
  $('pane').scrollTop = 0;
}

// --- Navigation -------------------------------------------------------------

// Construite avant DOMContentLoaded : le design system la prend en charge.
$('nav').append(...VIEWS.map((view) => el(
  'button',
  { type: 'button', class: view === current ? 'nav-item is-active' : 'nav-item', 'data-view-id': view.id },
  icon(view.icon),
  el('span', { i18n: `nav.${view.id}` }),
)));

function translateChrome() {
  $('nav').setAttribute('aria-label', t('nav.label'));
  $('pane').setAttribute('aria-label', t('nav.content'));
  $('capsule').setAttribute('aria-label', t('capsule.label'));
  // En fenêtre étroite, seule l’icône reste visible : le nom doit rester annoncé.
  $('theme-toggle').setAttribute('aria-label', t('theme.toggle'));
  $('theme-toggle').dataset.tip = t('theme.toggle');
  $('nav').querySelectorAll('.nav-item').forEach((item) => {
    const label = t(`nav.${item.dataset.viewId}`);
    item.dataset.tip = label;
    item.setAttribute('aria-label', label);
  });
}

function render() {
  const inSettings = screen() === settingsView;
  $('settings').hidden = !inSettings || !state;
  $('view').hidden = inSettings && !!state;
  leave();
  // La visionneuse porte sa propre flèche, au-dessus de l’image.
  $('header-back').replaceChildren(...(past.length && screen() !== viewer ? [backButton(() => goBack())] : []));
  setHeader({ title: t(`nav.${current.id}`), subtitle: t(`${current.id}.subtitle`), actions: [] });
  $('pane').classList.toggle('is-immersive', !!state && (screen() === viewer || (screen() === slideshow && !!show.slides)));
  if (!state) return;
  if (isFullscreen() && screen() !== viewer && screen() !== slideshow) setFullscreen(invoke, null, false);
  if (inSettings) {
    fillSettings(state, actions);
  } else {
    $('view').replaceChildren(...screen().render(context()));
  }
  if (!held) dock?.draw(true);
  // Le design system replace ses pastilles glissantes.
  window.DS.refresh();
  restoreFocus(() => ($('pane').classList.contains('is-immersive') ? $('next') ?? $('capsule').querySelector('.round') : $('title')));
}

/** Le contenu arrive après coup : on l’anime à ce moment, une seule fois. */
function arrived() {
  if (returning) {
    const { id, scroll, from } = returning;
    const here = $('view').querySelector('.media, .song, .card, .tile, .empty:not([aria-busy])');
    const target = id && $('view').querySelector(`[data-id="${id}"], #play-${id}`);
    if (!id && here) {
      returning = null;
      entering = false;
      $('pane').scrollTop = scroll;
      return;
    }
    if (target) {
      returning = null;
      entering = false;
      $('pane').scrollTop = scroll;
      if (target.getBoundingClientRect().bottom < 0 || target.getBoundingClientRect().top > innerHeight) target.scrollIntoView({ block: 'center' });
      target.focus({ preventScroll: true });
      if (from) glide(target.querySelector('.thumb'), from);
      return;
    }
    if ($('view').querySelector('.media, .song, .empty:not([aria-busy])')) returning = null;
  }
  if (entering && $('view').querySelector('.media, .card, .song, .empty:not([aria-busy]), .tile')) {
    entering = false;
    window.DS.enter($('view'));
    [...$('view').querySelectorAll('.media, .song')].slice(0, 22).forEach((node, i) => window.DS.animate(node, [{ opacity: 0, transform: 'translateY(10px)' }, {}], 260, { delay: i * 18 }));
  }
}

/** Fait partir un élément de la place `from` (une vignette, ou l’image en grand). */
function glide(node, from) {
  const to = node?.getBoundingClientRect();
  if (!to?.width || !from.width) return;
  const scale = Math.max(from.width / to.width, from.height / to.height);
  const x = from.left + from.width / 2 - (to.left + to.width / 2);
  const y = from.top + from.height / 2 - (to.top + to.height / 2);
  window.DS.animate(node, [{ transform: `translate(${x}px, ${y}px) scale(${scale})`, zIndex: 1 }, { transform: 'none', zIndex: 1 }]);
}

/** L’écran affiché, tel qu’on pourra le retrouver. */
const place = () => ({
  view: current, folder: currentFolder(), tab: currentTab(), viewing, detail, show, tool,
  scroll: $('pane').scrollTop,
});

const same = (a, b) => ['view', 'viewing', 'detail', 'show', 'tool'].every((key) => a[key] === b[key])
  && (a.view.id !== 'albums' || a.folder === b.folder) && (a.view.id !== 'music' || a.tab === b.tab);

/** Retient l’écran que l’on quitte. */
function remember(from = place()) {
  past.push(from);
  if (past.length > PAST) past.shift();
}

/** Retour à l’écran précédent, là où on l’avait laissé. */
function goBack() {
  const left = place();
  const to = past.pop();
  if (!to) return;
  const item = left.viewing && !left.detail && !left.tool ? left.viewing.list[left.viewing.index] : null;
  const from = item && $('stage')?.querySelector('img')?.getBoundingClientRect();
  ({ viewing, detail, show, tool } = to);
  showFolder(to.folder);
  showTab(to.tab);
  setView(to.view);
  const id = item?.id ?? left.detail?.id ?? left.tool?.id ?? (left.folder && left.folder !== to.folder ? `album-${left.folder}` : null);
  returning = screen() === current ? { id, scroll: to.scroll, from } : null;
  refresh();
  $('nav').querySelector('.is-active')?.scrollIntoView({ block: 'nearest' });
  // Un écran déjà prêt, comme les paramètres, ne passe pas par l’observateur.
  if (screen() === settingsView) { returning = null; $('pane').scrollTop = to.scroll; }
}

function openMedia(id, album = null) {
  remember();
  viewing = null;
  detail = { id, album };
  markOpened(id);
  refresh();
}

/** Reporte un nouveau nom ou une nouvelle version dans les listes gardées pour le retour. */
function updateItem(id, changes) {
  [viewing, ...past.map((one) => one.viewing)].forEach((one) => one?.list.forEach((item) => { if (item.id === id) Object.assign(item, changes); }));
}

const without = (one, id) => {
  if (!one) return one;
  const at = one.list.findIndex((item) => item.id === id);
  if (at < 0) return one;
  const list = one.list.filter((item) => item.id !== id);
  return list.length ? { ...one, list, index: Math.min(one.index - (at < one.index ? 1 : 0), list.length - 1) } : null;
};

/** Ôte un fichier disparu des écrans gardés pour le retour. */
function forget(id) {
  const kept = past.filter((one) => one.detail?.id !== id && one.tool?.id !== id)
    .map((one) => ({ ...one, was: one.viewing, viewing: without(one.viewing, id) }))
    .filter((one) => !one.was || one.viewing || one.detail || one.tool);
  past.splice(0, past.length, ...kept.map(({ was, ...one }) => one));
}

/** Le fichier n’est plus là : la visionneuse passe au suivant, sinon on revient en arrière. */
function dropItem(id) {
  forget(id);
  // Un autre écran ouvert entre-temps reste en place.
  const onViewer = screen() === viewer && viewing.list[viewing.index].id === id;
  if (onViewer) {
    viewing = without(viewing, id);
    if (viewing) { refresh(); return; }
  } else if (tool?.id !== id && detail?.id !== id) return;
  if (past.length) goBack(); else navigate(current.id);
}

/** Relit l’état et l’index après une pochette choisie ou un fichier retiré. */
async function refreshState() {
  [state, index] = await Promise.all([invoke('get_state').catch(() => state), invoke('get_index').catch(() => index)]);
  dock?.draw(true);
}

/** Retenu parmi les fichiers récents ; un échec ne gêne pas l’ouverture. */
const markOpened = (id) => invoke('mark_opened', { id }).catch(() => {});

function openTool(kind, id, modified) {
  remember();
  tool = { kind, id, modified };
  refresh();
}

function openViewer(list, at, album = null, event = null) {
  const from = event?.currentTarget?.querySelector('.thumb')?.getBoundingClientRect();
  remember();
  viewing = { list, index: at, album };
  refresh();
  const image = $('stage')?.querySelector('img');
  if (from && image) image.addEventListener('load', () => glide(image, from), { once: true });
}

function showItem(at) {
  viewing = { ...viewing, index: at };
  refresh();
}

function openSlideshow(folder, name) {
  remember();
  show = { folder, name, slides: null };
  refresh();
}

function runSlideshow(slides, random) {
  show = { ...show, slides, random, at: 0 };
  refresh();
}

/** Diaporama des images de la visionneuse, à partir de celle qui est affichée. */
function playFrom() {
  const slides = viewing.list.filter((item) => item.media !== 'video');
  remember();
  show = { slides, random: false, at: slides.indexOf(viewing.list[viewing.index]), origin: true };
  viewing = null;
  refresh();
}

/** `slide` : l’image affichée, retrouvée dans la visionneuse si l’on en vient. */
function closeSlideshow(slide) {
  const back = past.at(-1);
  if (show.origin && back?.viewing) back.viewing = { ...back.viewing, index: Math.max(0, back.viewing.list.indexOf(slide)) };
  goBack();
}

function openAlbum(folder, { replace = false } = {}) {
  const from = place();
  showFolder(folder);
  enter('albums', replace ? null : from);
}

function setView(view) {
  current = view;
  $('nav').querySelectorAll('.nav-item').forEach((item) => item.classList.toggle('is-active', item.dataset.viewId === current.id));
}

const navigate = (id) => enter(id, place());

/** `from` : l’écran quitté, retenu s’il diffère de celui qui s’ouvre. */
function enter(id, from) {
  tool = null;
  detail = null;
  viewing = null;
  show = null;
  setView(VIEWS.find((view) => view.id === id) ?? home);
  if (from && !same(from, place())) remember(from);
  $('banner').replaceChildren();
  entering = true;
  returning = null;
  render();
  $('nav').querySelector('.is-active')?.scrollIntoView({ block: 'nearest' });
  $('pane').scrollTop = 0;
  window.DS.animate($('header'), [{ opacity: 0, transform: 'translateY(10px)' }, {}], 260);
  arrived();
  if (current === settingsView) window.DS.enter($('settings'));
}

// La barre de lecture vit hors des vues : elle reste d’un écran à l’autre.
let dock = null;

function showQueue() {
  const from = place();
  showTab('now');
  enter('music', from);
}

// --- Actions ------------------------------------------------------------------

let onConfirm = null;

const showError = (code, retry) => $('banner').replaceChildren(faultBanner(code, retry));

const actions = {
  /** Exécute une commande qui renvoie le nouvel état. Retourne vrai en cas de succès. */
  async run(command, args) {
    $('banner').replaceChildren();
    // Un autre écran ouvert entre-temps garde ce qui y est saisi.
    const mine = generation;
    const redraw = () => { if (mine === generation || [home, settingsView].includes(screen())) render(); };
    try {
      const roots = state?.roots.length;
      state = await invoke(command, args);
      // Un emplacement ajouté ou réactivé se lit : la fin de cette analyse s’annonce.
      if ((command === 'add_root' && state.roots.length > roots) || (command === 'set_root_enabled' && args.enabled)) expectEnd();
      redraw();
      return true;
    } catch (code) {
      showError(String(code));
      redraw();
      return false;
    }
  },
  /** Lance ou interrompt l’analyse. */
  async analysis(command) {
    if (command === 'start_analysis') expectEnd(); else awaited = null;
    try {
      await invoke(command);
    } catch (code) {
      showError(String(code));
    }
    await refreshIndex();
  },
  confirm({ title, text, ok, run, safe = false }) {
    $('confirm-title').textContent = title;
    $('confirm-text').textContent = text;
    $('confirm-ok').textContent = ok;
    $('confirm-ok').className = safe ? 'btn primary' : 'btn danger';
    onConfirm = run;
    window.DSModal.open('confirm');
    // Le choix sans conséquence reçoit le focus.
    document.querySelector('#confirm [data-close]').focus();
  },
  confirmRemoval(root) {
    actions.confirm({
      title: t('confirm.rootTitle'),
      text: t('confirm.rootText', { name: root.display }),
      ok: t('action.remove'),
      run: () => actions.run('remove_root', { id: root.id }),
    });
  },
  /** Commande sans nouvel état : retourne sa réponse, ou undefined en cas d’échec. */
  async call(command, args) {
    $('banner').replaceChildren();
    try {
      return (await invoke(command, args)) ?? null;
    } catch (code) {
      showError(String(code));
      return undefined;
    }
  },
  /** Lecture sans conséquence : un échec ne se montre pas. */
  read: (command, args) => invoke(command, args).catch(() => null),
  fail: (code) => showError(String(code)),
  /** Contenu d’un écran, lu dans `host`. En cas d’échec, sa page d’erreur prend la place ; un
      contenu déjà affiché reste, avec un bandeau. */
  async load(host, command, args, retry) {
    try {
      return (await invoke(command, args)) ?? null;
    } catch (code) {
      const filled = host.childElementCount && !host.querySelector('[aria-busy], .fault');
      if (filled) showError(String(code), retry);
      else host.replaceChildren(faultPage(String(code), { retry }));
      return undefined;
    }
  },
  warn(text) {
    $('banner').replaceChildren(banner('warning', text));
  },
  notify(text) {
    $('banner').replaceChildren(banner('success', text));
  },
};

async function saveSettings(changes) {
  if (!state) return;
  state.settings = { ...state.settings, ...changes };
  try {
    await invoke('save_settings', { settings: state.settings });
  } catch (code) {
    showError(String(code));
  }
}

let applying = false;

function applySettings({ theme, accent, reducedMotion, language }) {
  applying = true;
  window.DS.setMotion(false);
  window.DS.setTheme(theme);
  window.DS.setAccent(accent);
  window.DS.setMotion(!reducedMotion);
  applying = false;
  applyLanguage(language);
}

function applyLanguage(language) {
  setLanguage(language);
  translateChrome();
  document.querySelectorAll('[data-lang-set]').forEach((button) => button.classList.toggle('is-active', button.dataset.langSet === language));
  window.DS.refresh();
}

function bindSettings({ motion, dateFromName, analysisNotice, startup, startMinimized, keepRunning }) {
  startup.addEventListener('ds:switch', async ({ detail }) => { await actions.call('set_startup', { on: detail.on }); showIntegration(actions); });
  startMinimized.addEventListener('ds:switch', ({ detail }) => saveSettings({ startMinimized: detail.on }));
  keepRunning.addEventListener('ds:switch', ({ detail }) => saveSettings({ keepRunning: detail.on }));
  analysisNotice.addEventListener('ds:switch', ({ detail }) => saveSettings({ analysisNotice: detail.on }));
  // Le design system applique le choix et l’annonce ; l’application l’enregistre.
  let later = null;
  document.documentElement.addEventListener('ds:change', ({ detail: { key, value } }) => {
    if (applying) return;
    if (key === 'theme') saveSettings({ theme: value });
    if (key === 'motion') saveSettings({ reducedMotion: !value });
    if (key === 'accent') {
      // Le sélecteur de couleur en propose des dizaines par seconde.
      clearTimeout(later);
      later = setTimeout(() => saveSettings({ accent: value }), 200);
    }
  });
  document.querySelectorAll('[data-lang-set]').forEach((button) => button.addEventListener('click', () => {
    applyLanguage(button.dataset.langSet);
    saveSettings({ language: button.dataset.langSet });
    render();
  }));
  document.querySelectorAll('[data-priority-set]').forEach((button) => button.addEventListener('click', () => {
    saveSettings({ datePriority: button.dataset.prioritySet });
    fillSettings(state, actions);
    window.DS.refresh();
  }));
  dateFromName.addEventListener('ds:switch', ({ detail }) => saveSettings({ dateFromName: detail.on }));
  motion.addEventListener('ds:switch', ({ detail }) => window.DS.setMotion(detail.on));
}

// --- Suivi de l’analyse --------------------------------------------------------

let timer = null;
// Analyse dont la fin sera annoncée : { at, seen }. Un fichier ajouté au fil de l’eau n’en est pas une.
let awaited = null;
// Une analyse très courte peut se finir entre deux interrogations.
const SHORT_MS = 1500;
/** `asked` : demandée par l’utilisateur, sa fin s’annonce même si elle n’a duré qu’un instant. */
const expectEnd = (asked = true) => { awaited = { at: performance.now(), seen: false, asked }; };

function announceEnd() {
  if (!awaited || !index) return;
  const { phase } = index.status;
  if (['scanning', 'analyzing'].includes(phase)) { awaited.seen = true; return; }
  if (phase === 'idle' && !awaited.seen && performance.now() - awaited.at < SHORT_MS) return;
  const known = awaited.seen || awaited.asked;
  awaited = null;
  if (!known || phase !== 'idle' || index.status.error || !state?.settings.analysisNotice) return;
  const { images: photos, videos: films, audios } = index.summary;
  toast(t('notice.done'), t('notice.count', { count: photos + films + audios }));
}

/** Interroge le moteur ; plus souvent pendant qu’il travaille. */
async function refreshIndex() {
  clearTimeout(timer);
  try {
    index = await invoke('get_index');
    announceEnd();
    if (state && screen() === current) current.update?.(context());
  } catch (code) {
    index = null;
  }
  const busy = ['scanning', 'analyzing'].includes(index?.status.phase);
  timer = setTimeout(refreshIndex, busy ? 500 : 1500);
}

// --- Récupération --------------------------------------------------------------

const freshDatabase = () => el('button', {
  type: 'button',
  class: 'btn',
  id: 'fresh-database',
  onclick: () => actions.confirm({
    title: t('recovery.title'),
    text: t('recovery.text'),
    ok: t('recovery.confirm'),
    run: () => invoke('set_database_aside').catch((code) => showError(String(code))),
  }),
}, t('recovery.action'));

// --- Fichiers confiés par Windows (« Ouvrir avec », double clic) ---------------

let incoming = null;
const GATHER_MS = 400;

async function openIncoming() {
  const files = await invoke('take_opened').catch(() => []);
  const visual = files.filter((file) => file.media !== 'audio');
  const songs = files.filter((file) => file.media === 'audio');
  if (songs.length) {
    const now = await actions.call('play_songs', { ids: songs.map((song) => song.id), start: 0, shuffle: null });
    if (now) dock.apply(now);
  }
  if (visual.length) openViewer(visual, 0);
  else if (songs.length) showQueue();
}

// --- Démarrage ----------------------------------------------------------------

const controls = buildSettings($('settings'), actions);

async function load() {
  $('banner').replaceChildren();
  $('view').replaceChildren(loading());
  try {
    state = await invoke('get_state');
    applySettings(state.settings);
    render();
    expectEnd(false);
    await refreshIndex();
    await openIncoming();
    // Repère pour les essais de bout en bout.
    document.body.dataset.ready = 'true';
  } catch (code) {
    state = null;
    render();
    $('settings').hidden = true;
    $('view').hidden = false;
    $('view').replaceChildren(faultPage(String(code), { retry: load, actions: [String(code) === 'corrupted' && freshDatabase()] }));
  }
}

// Une erreur que rien n’a prévue se voit, au lieu d’un écran qui ne répond plus. Les annulations
// du navigateur (vidéo quittée pendant son ouverture) n’en sont pas.
const surprise = (problem) => {
  if (!problem || problem.name === 'AbortError' || String(problem.message ?? problem).startsWith('ResizeObserver')) return;
  showError(String(problem.message ?? problem));
};
addEventListener('error', (event) => { if (event.error) surprise(event.error); });
addEventListener('unhandledrejection', (event) => surprise(event.reason));

document.addEventListener('DOMContentLoaded', () => {
  bindSettings(controls);
  $('nav').querySelectorAll('.nav-item').forEach((item) => item.addEventListener('click', () => navigate(item.dataset.viewId)));
  $('confirm-ok').addEventListener('click', () => onConfirm?.());
  document.addEventListener('keydown', (event) => {
    // Un champ de saisie ou une boîte de dialogue garde ses touches.
    if (!keys || !$('confirm').hidden || isDialogOpen() || event.ctrlKey || event.altKey || event.metaKey) return;
    if (event.target.matches?.('input:not([type=range]), textarea, select')) return;
    // Un curseur ne garde que les touches qui le déplacent.
    if (event.target.matches?.('input') && /^(Arrow|Page|Home|End)/.test(event.key)) return;
    // Après un clic dans la Capsule, Espace reste le geste de l’écran.
    if (event.key === ' ' && event.target.matches?.('button') && !(byMouse() && event.target.closest('#capsule'))) return;
    const key = event.key.length === 1 ? event.key.toLowerCase() : event.key;
    if (keys(key, event)) event.preventDefault();
  }, true); // Avant la modale : Échap ne doit pas fermer aussi l’écran derrière elle.
  new MutationObserver(() => {
    arrived();
    // Pendant un chargement ou un retour à la grille, la bonne commande n’est pas encore là.
    if (!returning && !$('view').querySelector('[aria-busy]')) restoreFocus(() => ($('pane').classList.contains('is-immersive') ? null : $('title')));
  }).observe($('view'), { childList: true, subtree: true });
  // La description lue suit l’infobulle quand elle change.
  new MutationObserver((changes) => changes.forEach(({ target }) => target.setAttribute('aria-description', target.dataset.tip ?? '')))
    .observe(document.body, { attributes: true, attributeFilter: ['data-tip'], subtree: true });
  connect(invoke);
  capsule = createCapsule($('capsule'));
  applyLanguage('fr');
  render();
  dock = createDock(capsule, context, { isFree: () => !held, onQueue: showQueue });
  window.__TAURI__.event.listen('opened', () => {
    // Plusieurs fichiers choisis dans l’Explorateur arrivent un par un : on les ouvre ensemble.
    clearTimeout(incoming);
    incoming = setTimeout(() => { if (state) openIncoming(); }, GATHER_MS);
  });
  load();
});
