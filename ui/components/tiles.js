// Vignettes : image servie par l’application, icône si elle n’existe pas.
import { el, icon } from './dom.js';
import { t } from '../i18n.js';

export const ICONS = { image: 'image', video: 'video', audio: 'music' };

export function picture(context, id, version, iconName, size = 256) {
  const frame = el('span', { class: 'thumb' }, icon(iconName));
  if (id !== null) {
    const image = el('img', { alt: '', decoding: 'async', loading: 'lazy', src: context.thumb(id, size, version) });
    image.addEventListener('load', () => frame.replaceChildren(image), { once: true });
    image.addEventListener('error', () => image.remove(), { once: true });
    frame.append(image);
  }
  return frame;
}

export const tile = (context, { id, version, iconName, title, lines, onOpen, data, selected, favorite }) => el(
  'li', {},
  el('button', { type: 'button', class: 'tile', 'data-name': data ?? title, onclick: onOpen, ...(selected === undefined ? {} : { 'aria-pressed': String(selected) }) },
    picture(context, id, version, iconName),
    el('span', { class: 'tile-title' }, favorite && el('span', { class: 'fav-mark', role: 'img', 'aria-label': t('favorites.mark') }, icon('star')), title),
    ...lines.filter(Boolean).map((line) => el('small', {}, line))),
);
