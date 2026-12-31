// Éléments communs à la visionneuse, au lecteur et au diaporama.
import { el, icon } from './dom.js';
import { t } from '../i18n.js';

/** Bouton à icône, nommé pour les lecteurs d’écran et l’infobulle. */
export function control(id, iconName, label, onClick) {
  return el('button', { type: 'button', class: 'btn ghost icon-only', id, 'data-tip': label, 'aria-label': label, onclick: onClick }, icon(iconName));
}

/** Flèche de retour, dans un cercle bien visible. */
export const backButton = (onClick) => el('button', { type: 'button', class: 'btn icon-only back', id: 'back', 'data-tip': t('action.back'), 'aria-label': t('action.back'), onclick: onClick }, icon('back'));

export const clock = (seconds) => {
  const s = Math.max(0, Math.floor(seconds || 0));
  const minutes = Math.floor(s / 60) % 60;
  const hours = Math.floor(s / 3600);
  const two = (n) => String(n).padStart(2, '0');
  return hours ? `${hours}:${two(minutes)}:${two(s % 60)}` : `${minutes}:${two(s % 60)}`;
};

const IDLE_MS = 3000;
let full = false;
let idle = null;

function mark(frame, on) {
  frame.classList.toggle('is-full', on);
  document.body.classList.toggle('has-full', on);
}

/** Plein écran : la fenêtre s’agrandit et la scène couvre toute la page. */
export async function setFullscreen(invoke, frame, on) {
  full = on;
  if (frame) mark(frame, on);
  else document.body.classList.remove('has-full');
  wake();
  try {
    await invoke('set_fullscreen', { on });
  } catch (code) {
    // La scène couvre quand même la page.
  }
}

/** Passer au fichier suivant garde le plein écran. */
export function keepFullscreen(frame) {
  if (full) mark(frame, true);
}

export const isFullscreen = () => full;

/** Ramène les commandes ; en plein écran, elles s’effacent après un temps sans geste. */
export function wake() {
  clearTimeout(idle);
  document.body.classList.remove('is-idle');
  if (full) idle = setTimeout(() => document.body.classList.add('is-idle'), IDLE_MS);
}
['pointermove', 'pointerdown', 'keydown'].forEach((name) => document.addEventListener(name, () => { if (full) wake(); }, true));
