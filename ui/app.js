// Point d’entrée : navigation, chargement de l’état et enregistrement des réglages.
import { el, icon } from './components/dom.js';
import { banner, errorBanner, loading } from './components/states.js';
import { setLanguage, t } from './i18n.js';
import home from './views/home.js';
import { images, videos } from './views/library.js';
import music, { showTab } from './views/music.js';
import { createDock } from './components/dock.js';
import albums from './views/albums.js';
import { favorites, recent, search } from './views/collections.js';
import duplicates from './views/duplicates.js';
import media from './views/media.js';
import { isFullscreen, setFullscreen } from './components/player.js';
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

const thumb = (id, size, version) => window.__TAURI__.core.convertFileSrc(`${id}-${size}-${version}`, 'thumb');
const source = (id, version) => window.__TAURI__.core.convertFileSrc(`${id}-${version}`, 'media');
const context = () => ({
  state, index, navigate, invoke, actions, thumb, source, detail, openMedia, closeMedia,
  markOpened, viewer: viewing, openViewer, showItem, closeViewer, openAlbum,
  slideshow: show, openSlideshow, runSlideshow, closeSlideshow,
  player: dock,
  tool, openTool, closeTool,
  rerender: refresh,
  onLeave: (fn) => leaving.push(fn),
  onKey: (fn) => { keys = fn; },
});

/** L’écran à montrer : la fiche passe devant la visionneuse, qui passe devant la vue. */
const screen = () => (tool && (tool.kind === 'print' ? printing : editor)) || (detail && media) || (viewing && viewer) || (show && slideshow) || current;

function leave() {
  leaving.forEach((fn) => fn());
  leaving = [];
  keys = null;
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
  { type: 'button', class: view === current ? 'nav-item is-active' : 'nav-item', 'data-view-id': view.id, 'data-tip': '' },
  icon(view.icon),
  el('span', { i18n: `nav.${view.id}` }),
)));

function translateChrome() {
  $('nav').setAttribute('aria-label', t('nav.label'));
  // En fenêtre étroite, seul l’icône reste visible : le nom doit rester annoncé.
  $('theme-toggle').setAttribute('aria-label', t('theme.toggle'));
  $('theme-toggle').dataset.tip = t('theme.toggle');
  $('nav').querySelectorAll('.nav-item').forEach((item) => {
    const label = t(`nav.${item.dataset.viewId}`);
    item.dataset.tip = label;
    item.setAttribute('aria-label', label);
  });
}

function render() {
  $('title').textContent = t(`nav.${current.id}`);
  $('subtitle').textContent = t(`${current.id}.subtitle`);
  const inSettings = current === settingsView && !detail;
  $('settings').hidden = !inSettings || !state;
  $('view').hidden = inSettings && !!state;
  if (!state) return;
  leave();
  if (isFullscreen() && screen() !== viewer && screen() !== slideshow) setFullscreen(invoke, null, false);
  if (inSettings) {
    fillSettings(state, actions);
  } else {
    $('view').replaceChildren(...screen().render(context()));
  }
  // Le design system repositionne ses rectangles glissants au redimensionnement.
  window.dispatchEvent(new Event('resize'));
}

// La fiche remplace la visionneuse : un renommage ou une suppression périmerait sa liste.
function openMedia(id, album = null) {
  viewing = null;
  detail = { id, album };
  markOpened(id);
  refresh();
}

/** Retenu parmi les fichiers récents ; un échec ne gêne pas l’ouverture. */
const markOpened = (id) => invoke('mark_opened', { id }).catch(() => {});

function closeMedia() {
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

function openViewer(list, at, album = null) {
  viewing = { list, index: at, album };
  refresh();
}

function showItem(at) {
  viewing = { ...viewing, index: at };
  refresh();
}

function closeViewer() {
  viewing = null;
  refresh();
}

function openSlideshow(folder, name) {
  show = { folder, name, slides: null };
  refresh();
}

function runSlideshow(slides) {
  show = { ...show, slides };
  refresh();
}

function closeSlideshow() {
  show = null;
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
  render();
  document.querySelectorAll('.pane .stagger').forEach((node, index) => node.style.setProperty('--stagger-index', index));
  $('pane').scrollTop = 0;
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
    try {
      state = await invoke(command, args);
      render();
      return true;
    } catch (code) {
      showError(String(code));
      render();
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
      $('pane').scrollTop = 0;
      return undefined;
    }
  },
  warn(text) {
    $('banner').replaceChildren(banner('warning', text));
  },
  notify(text) {
    $('banner').replaceChildren(banner('success', text));
    $('pane').scrollTop = 0;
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

function applySettings({ theme, style, accentHue, reducedMotion, language }) {
  window.DS.setMotion(reducedMotion);
  window.DS.setTheme(theme);
  window.DS.setStyle(style);
  window.DS.setHue(accentHue);
  applyLanguage(language);
}

function applyLanguage(language) {
  setLanguage(language);
  translateChrome();
  document.querySelectorAll('[data-lang-set]').forEach((button) => button.classList.toggle('is-active', button.dataset.langSet === language));
}

function bindSettings({ motion, dateFromName }) {
  document.querySelectorAll('[data-theme-set]').forEach((button) => button.addEventListener('click', () => saveSettings({ theme: button.dataset.themeSet })));
  document.querySelectorAll('[data-style-set]').forEach((button) => button.addEventListener('click', () => saveSettings({ style: button.dataset.styleSet })));
  document.querySelectorAll('.swatch').forEach((swatch) => swatch.addEventListener('click', () => saveSettings({ accentHue: Number(swatch.dataset.hue) })));
  document.querySelectorAll('[data-lang-set]').forEach((button) => button.addEventListener('click', () => {
    applyLanguage(button.dataset.langSet);
    saveSettings({ language: button.dataset.langSet });
    render();
  }));
  document.querySelectorAll('[data-priority-set]').forEach((button) => button.addEventListener('click', () => saveSettings({ datePriority: button.dataset.prioritySet })));
  dateFromName.addEventListener('click', () => saveSettings({ dateFromName: dateFromName.classList.contains('is-active') }));
  // Le design system bascule l’interrupteur ; on lit ensuite son état.
  motion.addEventListener('click', () => {
    const reducedMotion = motion.classList.contains('is-active');
    window.DS.setMotion(reducedMotion);
    saveSettings({ reducedMotion });
  });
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
  $('theme-toggle').addEventListener('click', () => {
    const theme = document.documentElement.dataset.theme === 'dark' ? 'light' : 'dark';
    window.DS.setTheme(theme);
    saveSettings({ theme });
  });
  $('confirm-ok').addEventListener('click', () => onConfirm?.());
  document.addEventListener('keydown', (event) => {
    // Un champ de saisie ou une boîte de dialogue garde ses touches.
    if (!keys || !$('confirm').hidden || isDialogOpen() || event.ctrlKey || event.altKey || event.metaKey) return;
    if (event.target.matches?.('input, textarea, select')) return;
    if (event.key === ' ' && event.target.matches?.('button')) return;
    const key = event.key.length === 1 ? event.key.toLowerCase() : event.key;
    if (keys(key)) event.preventDefault();
  });
  applyLanguage('fr');
  render();
  dock = createDock($('dock'), context, showQueue);
  load();
});
