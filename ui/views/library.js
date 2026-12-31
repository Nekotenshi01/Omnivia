// Images et Vidéos : chaque contenu une seule fois, le plus récent d’abord, par mois.
import { el } from '../components/dom.js';
import { fileMenu } from '../components/actions.js';
import { createSelection } from '../components/selection.js';
import { mediaDate, month } from '../components/format.js';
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
    context.header({ subtitle: t('library.count', { count: page.total }), actions: [selection.sync(context, page.total > 0)] });
    if (!page.total) {
      target.replaceChildren(empty(iconName, t('library.empty'),
        el('button', { type: 'button', class: 'btn', onclick: () => context.navigate('settings') }, t('action.openSettings'))));
      return;
    }
    const groups = new Map();
    page.items.forEach((item, position) => {
      const key = month(item.date);
      if (!groups.has(key)) groups.set(key, []);
      groups.get(key).push(tile(context, {
        id: item.id,
        version: item.modified,
        iconName: ICONS[media],
        title: item.title ?? item.name,
        data: item.name,
        lines: [mediaDate(item.date)],
        copies: item.copies,
        // Une photo se passe de légende ; une vidéo se reconnaît à son nom.
        bare: media === 'image',
        menu: selection.active ? undefined : fileMenu(context, { ...item, media }, () => { shown = ''; load(context); }),
        ...selection.tile(item, (event) => context.openViewer(page.items.map((i) => ({ ...i, media })), position, null, event)),
      }));
    });
    target.replaceChildren(
      el('div', { id: 'library' }, ...[...groups].map(([label, tiles]) => el('section', { class: 'media-group' },
        el('h2', {}, label),
        el('ul', { class: media === 'image' ? 'media-grid is-dense' : 'media-grid' }, ...tiles)))),
      ...(page.items.length < page.total ? [el('div', { class: 'actions' },
        el('button', { type: 'button', class: 'btn', onclick: () => { pages += 1; load(context); } }, t('albums.more', { shown: page.items.length, total: page.total })))] : []));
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
export const videos = library('videos', 'film', 'video');
