// Vignettes : image servie par l’application, icône et nom si elle n’existe pas.
import { el, icon } from './dom.js';
import { framed, makeFrame } from './frames.js';
import { t } from '../i18n.js';

export const ICONS = { image: 'image', video: 'film', audio: 'music' };

export function picture(context, id, version, iconName, size = 512, name = null) {
  const frame = el('span', { class: 'thumb' }, icon(iconName), name && el('span', { class: 'thumb-name' }, name));
  if (id !== null) {
    const image = el('img', { alt: '', decoding: 'async', loading: 'lazy', src: context.thumb(id, size, version) });
    image.addEventListener('load', () => frame.replaceChildren(image), { once: true });
    image.addEventListener('error', async () => {
      image.remove();
      if (iconName !== 'film') return;
      // En attendant, ou si rien n’est lisible, la vignette garde un fond et son icône.
      frame.classList.add('is-made');
      if (await makeFrame(context, id, version) && frame.isConnected) {
        const made = el('img', { alt: '', decoding: 'async', src: context.thumb(id, size, framed(version)) });
        made.addEventListener('load', () => { frame.classList.remove('is-made'); frame.replaceChildren(made); }, { once: true });
      }
    }, { once: true });
    frame.append(image);
  }
  return frame;
}

/** `bare` : l’image seule, son nom restant annoncé et visible si elle manque. */
export const tile = (context, { id, key = id, version, iconName, title, lines = [], onOpen, data, selected, favorite, copies = 0, bare = false, menu }) => {
  const details = lines.filter(Boolean);
  return el('li', {},
    el('button', {
      type: 'button',
      class: 'media',
      'data-name': data ?? title,
      'data-id': String(key),
      onclick: onOpen,
      ...(menu ? { oncontextmenu: menu } : {}),
      ...(bare ? { 'aria-label': [title, ...details].join(', '), 'data-tip': title } : {}),
      ...(selected === undefined ? {} : { 'aria-pressed': String(selected) }),
    },
    picture(context, id, version, iconName, 512, bare ? title : null),
    selected !== undefined && el('span', { class: 'mark pick-mark' }, icon('ok')),
    favorite && el('span', { class: 'mark fav-mark', role: 'img', 'aria-label': t('favorites.mark') }, icon('star')),
    copies > 1 && el('span', { class: 'mark copies-mark' }, icon('copy'), t('library.copies', { count: copies })),
    !bare && el('span', { class: 'media-title' }, title),
    ...(bare ? [] : details.map((line) => el('small', {}, line)))));
};

/** Sélecteur : une rainure, une pastille qui glisse (design system). */
export function segmented(options, current, onPick, { id, label, name = 'data-value' } = {}) {
  const box = el('div', { class: 'segmented', role: 'group', ...(id ? { id } : {}), ...(label ? { 'aria-label': label } : {}) });
  const mark = (value) => {
    box.querySelectorAll('button').forEach((button) => {
      const on = button.getAttribute(name) === String(value);
      button.classList.toggle('is-active', on);
      button.setAttribute('aria-pressed', String(on));
    });
    window.DS.refresh();
  };
  box.append(...options.map(([value, text, props = {}]) => el('button', {
    type: 'button', [name]: String(value), ...props, onclick: () => { mark(value); onPick(value); },
  }, text)));
  mark(current);
  // La pastille se place une fois la rainure affichée.
  requestAnimationFrame(() => window.DS.refresh());
  return Object.assign(box, { mark });
}
