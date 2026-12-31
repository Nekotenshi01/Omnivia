// Point d’entrée : navigation, chargement de l’état et enregistrement des réglages.
import { el, icon } from './components/dom.js';
import { banner, errorBanner, loading } from './components/states.js';
import { setLanguage, t } from './i18n.js';
import home from './views/home.js';
import { images, videos } from './views/library.js';
import music, { showTab } from './views/music.js';
import { byMouse, restoreFocus } from './components/focus.js';
import { createCapsule } from './components/capsule.js';
import { createDock } from './components/dock.js';
import albums from './views/albums.js';
import { favorites, recent, search } from './views/collections.js';
import duplicates from './views/duplicates.js';
import media from './views/media.js';
import { control, isFullscreen, setFullscreen } from './components/player.js';
import viewer from './views/viewer.js';
import editor from './views/editor.js';
import printing from './views/print.js';
import { isDialogOpen } from './components/dialog.js';
import slideshow from './views/slideshow.js';
import { showFolder } from './views/albums.js';
import { buildSettings, fillSettings } from './views/settings.js';

const settingsView = { id: 'settings', icon: 'sliders' };
const VIEWS = [home, images, videos, music, albums, duplicates, favorites, recent, search, settingsView];

const $ = (id) => document.getElementById(id);
const invoke = (command, args) => window.__TAURI__.core.invoke(command, args);

let state = null;
let index = null;
let current = home;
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

const thumb = (id, size, version) => window.__TAURI__.core.convertFileSrc(`${id}-${size}-${version}`, 'thumb');
const source = (id, version) => window.__TAURI__.core.convertFileSrc(`${id}-${version}`, 'media');
const context = () => {
  const mine = generation;
  const live = (action) => (...args) => (mine === generation ? action(...args) : undefined);
  return {
    state, index, navigate, invoke, actions, thumb, source, detail, openMedia, closeMedia,
    markOpened, viewer: viewing, openViewer, showItem, closeViewer, openAlbum,
    slideshow: show, openSlideshow, runSlideshow, playFrom, closeSlideshow,
    player: dock,
    tool, openTool, closeTool,
    rerender: refresh,
    isCurrent: () => mine === generation,
    header: live(setHeader),
    capsule: live((role, parts, on) => { held = true; capsule.show(role, parts, on); }),
    releaseCapsule: live(() => { const was = held; held = false; dock?.draw(was); }),
    onLeave: (fn) => leaving.push(fn),
    onKey: live((fn) => { keys = fn; }),
  };
};

/** En-tête de l’écran : un nom, une ligne, un retour et une ou deux commandes. */
function setHeader({ title, subtitle, back, actions: commands } = {}) {
  if (title !== undefined) $('title').textContent = title;
  if (subtitle !== undefined) $('subtitle').textContent = subtitle;
  if (back) $('header-back').replaceChildren(control('back', 'left', t('action.back'), back));
  if (commands) $('header-actions').replaceChildren(...commands.filter(Boolean));
}

/** L’écran à montrer : la fiche passe devant la visionneuse, qui passe devant la vue. */
const screen = () => (tool && (tool.kind === 'print' ? printing : editor)) || (detail && media) || (viewing && viewer) || (show && slideshow) || current;

function leave() {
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
  $('header-back').replaceChildren();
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
    const target = $('view').querySelector(`[data-id="${id}"], #sheet-${id}`);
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
  window.DS.animate(node, [{ transform: `translate(${x}px, ${y}px) scale(${scale})` }, { transform: 'none' }]);
}

// La fiche remplace la visionneuse : un renommage ou une suppression périmerait sa liste.
function openMedia(id, album = null) {
  // Au retour, on retrouve le fichier à sa place dans la liste.
  const back = { id, scroll: viewing ? viewing.scroll : $('pane').scrollTop };
  viewing = null;
  detail = { id, album, back };
  markOpened(id);
  refresh();
}

/** Retenu parmi les fichiers récents ; un échec ne gêne pas l’ouverture. */
const markOpened = (id) => invoke('mark_opened', { id }).catch(() => {});

function closeMedia() {
  returning = detail?.back ?? null;
  detail = null;
  refresh();
}

function openTool(kind, id, modified) {
  tool = { kind, id, modified };
  refresh();
}

function closeTool() {
  tool = null;
  refresh();
}

function openViewer(list, at, album = null, event = null) {
  const from = event?.currentTarget?.querySelector('.thumb')?.getBoundingClientRect();
  viewing = { list, index: at, album, scroll: $('pane').scrollTop };
  refresh();
  const image = $('stage')?.querySelector('img');
  if (from && image) image.addEventListener('load', () => glide(image, from), { once: true });
}

function showItem(at) {
  viewing = { ...viewing, index: at };
  refresh();
}

function closeViewer() {
  const from = $('stage')?.querySelector('img')?.getBoundingClientRect();
  returning = { id: viewing.list[viewing.index].id, scroll: viewing.scroll, from };
  viewing = null;
  refresh();
}

function openSlideshow(folder, name) {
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
  show = { slides, random: false, at: slides.indexOf(viewing.list[viewing.index]), back: viewing };
  viewing = null;
  refresh();
}

/** `slide` : l’image affichée, retrouvée dans la visionneuse si l’on en vient. */
function closeSlideshow(slide) {
  const { back } = show;
  show = null;
  if (back) viewing = { ...back, index: Math.max(0, back.list.indexOf(slide)) };
  refresh();
}

function openAlbum(folder) {
  showFolder(folder);
  navigate('albums');
}

function navigate(id) {
  tool = null;
  detail = null;
  viewing = null;
  show = null;
  current = VIEWS.find((view) => view.id === id) ?? home;
  $('nav').querySelectorAll('.nav-item').forEach((item) => item.classList.toggle('is-active', item.dataset.viewId === current.id));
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
  showTab('now');
  navigate('music');
}

// --- Actions ------------------------------------------------------------------

let onConfirm = null;

const showError = (code, retry) => $('banner').replaceChildren(errorBanner(t(`error.${code}`), retry));

const actions = {
  /** Exécute une commande qui renvoie le nouvel état. Retourne vrai en cas de succès. */
  async run(command, args) {
    $('banner').replaceChildren();
    // Un autre écran ouvert entre-temps garde ce qui y est saisi.
    const mine = generation;
    const redraw = () => { if (mine === generation || [home, settingsView].includes(screen())) render(); };
    try {
      state = await invoke(command, args);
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

function bindSettings({ motion, dateFromName }) {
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

/** Interroge le moteur ; plus souvent pendant qu’il travaille. */
async function refreshIndex() {
  clearTimeout(timer);
  try {
    index = await invoke('get_index');
    if (state && screen() === current) current.update?.(context());
  } catch (code) {
    index = null;
  }
  const busy = ['scanning', 'analyzing'].includes(index?.status.phase);
  timer = setTimeout(refreshIndex, busy ? 500 : 1500);
}

// --- Récupération --------------------------------------------------------------

function offerFreshDatabase() {
  $('banner').append(el('div', { class: 'actions' }, el('button', {
    type: 'button',
    class: 'btn',
    id: 'fresh-database',
    onclick: () => actions.confirm({
      title: t('recovery.title'),
      text: t('recovery.text'),
      ok: t('recovery.confirm'),
      run: () => invoke('set_database_aside').catch((code) => showError(String(code))),
    }),
  }, t('recovery.action'))));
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
    await refreshIndex();
    // Repère pour les essais de bout en bout.
    document.body.dataset.ready = 'true';
  } catch (code) {
    state = null;
    $('view').replaceChildren();
    showError(String(code), load);
    if (String(code) === 'corrupted') offerFreshDatabase();
    render();
  }
}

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
  capsule = createCapsule($('capsule'));
  applyLanguage('fr');
  render();
  dock = createDock(capsule, context, { isFree: () => !held, onQueue: showQueue });
  load();
});
