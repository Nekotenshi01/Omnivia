// Éléments communs à la visionneuse, au lecteur et au diaporama.
import { el, icon } from './dom.js';

/** Bouton à icône, nommé pour les lecteurs d’écran et l’infobulle. */
export function control(id, iconName, label, onClick) {
  return el('button', { type: 'button', class: 'btn icon-only', id, 'data-tip': label, 'aria-label': label, onclick: onClick }, icon(iconName));
}

export const clock = (seconds) => {
  const s = Math.max(0, Math.floor(seconds || 0));
  const minutes = Math.floor(s / 60) % 60;
  const hours = Math.floor(s / 3600);
  const two = (n) => String(n).padStart(2, '0');
  return hours ? `${hours}:${two(minutes)}:${two(s % 60)}` : `${minutes}:${two(s % 60)}`;
};

let full = false;

function mark(frame, on) {
  frame.classList.toggle('is-full', on);
  document.body.classList.toggle('has-full', on);
}

/** Plein écran : la fenêtre s’agrandit et la scène couvre toute la page. */
export async function setFullscreen(invoke, frame, on) {
  full = on;
  if (frame) mark(frame, on);
  else document.body.classList.remove('has-full');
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
