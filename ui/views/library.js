// Images, Vidéos, Musique : chaque contenu une seule fois, le plus récent d’abord.
import { el } from '../components/dom.js';
import { createSelection } from '../components/selection.js';
import { mediaDate } from '../components/format.js';
import { empty } from '../components/states.js';
import { ICONS, tile } from '../components/tiles.js';
import { t } from '../i18n.js';

const library = (id, iconName, media) => {
  let pages = 1;
  let shown = '';
  let revision = null;
  let host = null;
  let latest = null;
  const selection = createSelection(() => { shown = ''; load(latest); });

  async function load(context) {
    latest = context;
    const target = host;
    // Une relecture n’efface pas le message affiché.
    const page = await context.invoke('get_library', { media, pages }).catch(() => context.actions.call('get_library', { media, pages }));
    if (!page || target !== host) return;
    const signature = JSON.stringify(page);
    if (signature === shown) return;
    shown = signature;
    if (!page.total) {
      target.replaceChildren(empty(iconName, t('library.empty'),
        el('button', { type: 'button', class: 'btn', onclick: () => context.navigate('settings') }, t('action.openSettings'))));
      return;
    }
    target.replaceChildren(el('section', { class: 'card' },
      el('div', { class: 'player-row start' },
        !selection.active && el('span', { class: 'meta grow', role: 'status' }, t('library.count', { count: page.total })),
        selection.bar(context)),
      el('ul', { class: media === 'audio' ? 'tiles is-list' : 'tiles', id: 'library' }, ...page.items.map((item, position) => tile(context, {
        id: media === 'audio' ? null : item.id,
        version: item.modified,
        iconName: ICONS[media],
        title: item.title ?? item.name,
        data: item.name,
        lines: [mediaDate(item.date), item.copies > 1 && t('library.copies', { count: item.copies })],
        ...selection.tile(item, () => (media === 'audio' ? context.openMedia(item.id) : context.openViewer(page.items.map((i) => ({ ...i, media })), position))),
      }))),
      page.items.length < page.total && el('div', { class: 'actions' },
        el('button', { type: 'button', class: 'btn', onclick: () => { pages += 1; load(context); } }, t('albums.more', { shown: page.items.length, total: page.total })))));
  }

  return {
    id,
    icon: iconName,
    update: (context) => {
      if (context.index && context.index.status.revision !== revision) {
        revision = context.index.status.revision;
        load(context);
      }
    },
    render: (context) => {
      host = el('div', { class: 'stack' });
      shown = '';
      revision = context.index?.status.revision ?? null;
      load(context);
      return [host];
    },
  };
};

export const images = library('images', 'image', 'image');
export const videos = library('videos', 'video', 'video');
