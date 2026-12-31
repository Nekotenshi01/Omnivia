// Recherche, Favoris et Récents : la même grille, avec un filtre par type.
import { el, icon } from '../components/dom.js';
import { fileMenu } from '../components/actions.js';
import { mediaDate } from '../components/format.js';
import { createSelection } from '../components/selection.js';
import { empty } from '../components/states.js';
import { ICONS, segmented, tile } from '../components/tiles.js';
import { named, t } from '../i18n.js';

const KINDS = [['all', 'filter.all'], ['image', 'nav.images'], ['video', 'nav.videos'], ['audio', 'nav.music']];
const TYPING_MS = 200;

/** `fetch` lit une page, `draw` en fait des cartes, `top` donne ce qui précède la liste. */
function collection(id, iconName, { fetch, draw, top, selectable = true, actions = () => [] }) {
  let kind = 'all';
  let pages = 1;
  let shown = '';
  let revision = null;
  let host = null;
  let latest = null;
  let ticket = 0;
  const selection = createSelection(() => { shown = ''; load(latest); });

  async function load(context) {
    latest = context;
    const target = host;
    ticket += 1;
    const mine = ticket;
    const page = await fetch(context, { media: kind === 'all' ? null : kind, pages });
    if (!page || target !== host || mine !== ticket) return;
    const signature = JSON.stringify(page);
    if (signature === shown) return;
    shown = signature;
    const select = selection.sync(context, selectable && page.total > 0);
    context.header({ subtitle: page.blank ? t(`${id}.subtitle`) : t(`${id}.count`, { count: page.total }), actions: [...actions({ context, page, restart }), select] });
    target.replaceChildren(...draw({ context, page, kind, selection, grid, more, restart }).filter(Boolean));
  }

  /** Ce qui est affiché change : une sélection invisible serait dangereuse. */
  function restart(context) {
    pages = 1;
    shown = '';
    selection.reset();
    return load(context);
  }

  const filter = (context) => segmented(KINDS.map(([value, key]) => [value, t(key)]), kind, (value) => { kind = value; restart(context); }, { label: t('filter.label'), name: 'data-kind' });

  /** Images et vidéos vont à la visionneuse, qui parcourt `items` ; une musique, à sa fiche. */
  function grid(context, items, all = items) {
    const visual = all.filter((item) => item.media !== 'audio');
    return el('ul', { class: 'media-grid' }, ...items.map((item) => tile(context, {
      id: item.media === 'audio' ? null : item.id,
      key: item.id,
      version: item.modified,
      iconName: ICONS[item.media],
      title: item.title ?? item.name,
      data: item.name,
      favorite: item.favorite,
      lines: [mediaDate(item.date), item.album],
      menu: selection.active ? undefined : fileMenu(context, item, () => { shown = ''; load(context); }),
      ...selection.tile(item, (event) => (item.media === 'audio' ? context.openMedia(item.id) : context.openViewer(visual, visual.indexOf(item), null, event))),
    })));
  }

  const more = (context, page) => page.items.length < page.total && el('div', { class: 'actions' },
    el('button', { type: 'button', class: 'btn', onclick: () => { pages += 1; load(context); } }, t('albums.more', { shown: page.items.length, total: page.total })));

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
      host = el('div', { class: 'stack', id: 'results' });
      shown = '';
      revision = context.index?.status.revision ?? null;
      load(context);
      return [...top({ context, filter: filter(context), restart }), host];
    },
  };
}

/** Lecture simple : elle n’efface pas le message affiché, sauf en cas d’échec. */
const read = (context, command, args) => context.invoke(command, args).catch(() => context.actions.call(command, args));

const list = ({ context, page, grid, more }, title) => el('section', { class: 'media-group' },
  title && el('h2', {}, title),
  grid(context, page.items),
  more(context, page));

// --- Recherche -------------------------------------------------------------

let query = '';

export const search = collection('search', 'search', {
  fetch: (context, args) => (query.trim() ? read(context, 'search', { ...args, query }) : { items: [], albums: [], total: 0, blank: true }),
  top: ({ context, filter, restart }) => {
    let timer = null;
    const input = el('input', { type: 'search', id: 'query', maxLength: 200, autocomplete: 'off', value: query });
    input.addEventListener('input', () => {
      query = input.value;
      clearTimeout(timer);
      timer = setTimeout(() => restart(context), TYPING_MS);
    });
    context.onLeave(() => clearTimeout(timer));
    // Une fois la vue en place : on vient ici pour taper.
    queueMicrotask(() => input.focus({ preventScroll: true }));
    return [el('div', { class: 'filters' }, el('label', { class: 'field' }, el('span', {}, t('search.label')), input), filter)];
  },
  draw: (view) => {
    const { context, page, restart } = view;
    if (page.blank) return [empty('search', t('search.help'))];
    if (!page.total && !page.albums.length) {
      return [empty('search', t('search.none', { query: query.trim() }), el('button', {
        type: 'button',
        class: 'btn',
        id: 'clear-query',
        onclick: () => {
          query = '';
          const input = document.getElementById('query');
          input.value = '';
          input.focus();
          restart(context);
        },
      }, t('search.clear')))];
    }
    return [
      page.albums.length > 0 && el('section', { class: 'card' },
        el('h2', {}, t('search.albums')),
        el('ul', { class: 'list', id: 'album-hits' }, ...page.albums.map((album) => el('li', {},
          icon('folder'),
          el('span', { class: 'grow' }, album.name, el('small', {}, t('albums.count', { count: album.count }))),
          el('button', { type: 'button', class: 'btn', 'aria-label': named(t('albums.open'), album.name), onclick: () => context.openAlbum(album.id) }, t('albums.open')))))),
      page.total > 0 && list(view, t('search.files')),
    ];
  },
});

// --- Favoris ---------------------------------------------------------------

export const favorites = collection('favorites', 'star', {
  fetch: (context, args) => read(context, 'get_favorites', args),
  top: ({ filter }) => [filter],
  draw: (view) => (view.page.total
    ? [list(view)]
    : [empty('star', t(view.kind === 'all' ? 'favorites.empty' : 'filter.none'))]),
});

// --- Récents ---------------------------------------------------------------

const PERIODS = [
  ['recent.today', (days) => days === 0],
  ['recent.week', (days) => days > 0 && days <= 7],
  ['recent.older', (days) => days > 7],
];

export const recent = collection('recent', 'clock', {
  fetch: (context, { media }) => read(context, 'get_recents', { media }),
  selectable: false,
  top: ({ filter }) => [filter],
  actions: ({ context, page, restart }) => [page.total > 0 && el('button', {
    type: 'button',
    class: 'btn',
    id: 'clear-recents',
    onclick: () => context.actions.confirm({
      title: t('recent.clearTitle'),
      text: t('recent.clearText'),
      ok: t('recent.clear'),
      safe: true,
      run: async () => { if (await context.actions.call('clear_recents') !== undefined) restart(context); },
    }),
  }, t('recent.clear'))],
  draw: ({ context, page, kind, grid }) => {
    if (!page.total) return [empty('clock', t(kind === 'all' ? 'recent.empty' : 'filter.none'))];
    return PERIODS.map(([key, test]) => {
      const items = page.items.filter((item) => test(item.days));
      return items.length > 0 && el('section', { class: 'media-group', 'data-period': key }, el('h2', {}, t(key)), grid(context, items, page.items));
    });
  },
});
