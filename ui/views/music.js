// Musique : les pistes, les playlists et la liste de lecture.
import { el, icon } from '../components/dom.js';
import { cover } from '../components/dock.js';
import { clock, control } from '../components/player.js';
import { empty } from '../components/states.js';
import { named, t } from '../i18n.js';
import { once } from '../components/dialog.js';
import { badge } from '../components/states.js';

const TABS = ['songs', 'playlists', 'now'];
let tab = 'songs';
let pages = 1;
let selected = null;
// Piste dont on choisit la playlist, et champ de renommage ouvert.
let adding = null;
let renaming = false;
// Nom de playlist en cours de saisie : un changement de morceau ne l’efface pas.
let draft = '';
// Redessine la vue ouverte quand l’analyse change ce qu’elle montre.
let redraw = null;
let revision = null;

/** Onglet à montrer à la prochaine ouverture. */
export function showTab(name) {
  tab = name;
}

const line = (context, song, index, actions, { current = false, onPlay, name } = {}) => el(
  'li',
  { class: current ? 'song is-current' : 'song', 'data-name': song?.title ?? name, ondblclick: ({ target }) => { if (!target.closest('button')) onPlay?.(); } },
  cover(context, song),
  el('b', {}, song?.title ?? name),
  song ? el('span', { class: 'meta artist' }, [song.artist, song.album].filter(Boolean).join(' · ')) : el('span', { class: 'missing' }, badge('error', t('playlist.missing'))),
  el('span', { class: 'meta time' }, song?.duration_ms ? clock(song.duration_ms / 1000) : ''),
  el('span', { class: 'actions' }, ...actions.map((action) => {
    // Le nom dit de quelle piste il s’agit ; l’infobulle reste courte.
    action.setAttribute('aria-label', named(action.dataset.tip, song?.title ?? name));
    return action;
  })),
);

const button = (id, iconName, label, onclick, kind = '') => el('button', { type: 'button', class: `btn ${kind}`.trim(), id, onclick: once(async () => onclick()) }, icon(iconName), label);

function render(context) {
  const host = el('div', { class: 'stack' });
  const body = el('div', { class: 'stack' });
  let ticket = 0;
  let seen = '';
  // Le panneau des modes suit le lecteur ; un seul à la fois.
  let stopModes = null;

  const tabs = el('div', { class: 'tabs', role: 'tablist', 'aria-label': t('nav.music') },
    ...TABS.map((name) => el('button', {
      type: 'button', class: name === tab ? 'tab is-active' : 'tab', role: 'tab', id: `tab-${name}`, 'data-view': name, tabIndex: name === tab ? 0 : -1, 'aria-selected': String(name === tab),
      onclick: () => { tab = name; adding = null; renaming = false; context.rerender(); },
    }, t(`music.tab.${name}`))),
    el('i', { class: 'tab-indicator' }));
  // Les flèches changent d’onglet et de contenu ; le design system seul ne changerait que l’onglet.
  tabs.addEventListener('keydown', (event) => {
    const step = { ArrowLeft: -1, ArrowRight: 1 }[event.key];
    if (!step) return;
    event.preventDefault();
    event.stopPropagation();
    const next = TABS[(TABS.indexOf(tab) + step + TABS.length) % TABS.length];
    document.getElementById(`tab-${next}`).focus();
    document.getElementById(`tab-${next}`).click();
  });
  host.append(tabs, body);
  context.header({ actions: [] });

  const call = context.actions.call;
  // Une simple lecture n’efface pas le message affiché.
  const read = (command, args) => context.invoke(command, args).catch(() => call(command, args));
  const play = async (args) => {
    const next = await call('play_songs', { ids: null, start: 0, shuffle: null, ...args });
    if (next) context.player.apply(next);
  };

  async function songs() {
    const mine = ++ticket;
    const [page, playlists] = await Promise.all([read('get_songs', { pages }), read('get_playlists')]);
    if (!page || !playlists || mine !== ticket) return;
    if (!page.total) {
      body.replaceChildren(empty('music', t('library.empty'), el('button', { type: 'button', class: 'btn', onclick: () => context.navigate('settings') }, t('action.openSettings'))));
      return;
    }
    const ids = page.items.map((song) => song.id);
    const current = context.player.state?.track?.id;
    const choices = (song) => el('li', { class: 'choices', role: 'group', 'aria-label': t('playlist.addTo') },
      el('span', { class: 'meta' }, playlists.length ? t('playlist.addTo') : t('playlist.none')),
      ...playlists.map((list) => el('button', {
        type: 'button', class: 'btn', 'data-playlist': list.name,
        onclick: async () => {
          if (await call('add_to_playlist', { id: list.id, files: [song.id] }) === undefined) return;
          adding = null;
          context.actions.notify(t('playlist.added', { name: list.name }));
          songs();
        },
      }, list.name)),
      el('button', { type: 'button', class: 'btn ghost', onclick: () => { adding = null; songs(); } }, t('action.cancel')));
    context.header({
      subtitle: t('music.count', { count: page.total }),
      actions: [
        button('play-all', 'play', t('music.playAll'), () => play({ shuffle: false }), 'primary'),
        button('play-random', 'shuffle', t('music.shuffleAll'), () => play({ shuffle: true })),
      ],
    });
    body.replaceChildren(
      el('ul', { class: 'songs', id: 'songs' }, ...page.items.flatMap((song, index) => {
        const start = once(async () => play({ ids, start: index }));
        const row = line(context, song, index, [
          control(`play-${song.id}`, 'play', t('viewer.play'), start),
          control(`add-${song.id}`, 'plus', t('playlist.addTo'), () => { adding = adding === song.id ? null : song.id; songs(); }),
          control(`sheet-${song.id}`, 'info', t('media.information'), () => context.openMedia(song.id)),
        ], { current: song.id === current, onPlay: () => play({ ids, start: index }) });
        return adding === song.id ? [row, choices(song)] : [row];
      })),
      page.items.length < page.total && el('div', { class: 'actions' },
        el('button', { type: 'button', class: 'btn', onclick: () => { pages += 1; songs(); } }, t('albums.more', { shown: page.items.length, total: page.total }))) || '');
  }

  async function playlists() {
    const mine = ++ticket;
    const lists = await read('get_playlists');
    if (!lists || mine !== ticket) return;
    const list = lists.find((l) => l.id === selected) ?? lists[0] ?? null;
    selected = list?.id ?? null;
    const lines = list ? await read('get_playlist', { id: list.id }) : [];
    if (!lines || mine !== ticket) return;
    const name = el('input', { type: 'text', id: 'playlist-name', maxLength: 100, 'aria-label': t('playlist.newName'), placeholder: t('playlist.newName'), value: draft, oninput: () => { draft = name.value; } });
    const create = el('form', { class: 'add-row', onsubmit: once(async () => {
      const id = await call('create_playlist', { name: name.value });
      if (id === undefined) return;
      draft = '';
      selected = id;
      renaming = false;
      playlists();
    }) }, el('label', { class: 'field' }, el('span', {}, t('playlist.new')), name), el('button', { type: 'submit', class: 'btn', id: 'create' }, t('playlist.create')));
    const chooser = el('section', { class: 'stack' },
      lists.length > 0 && el('ul', { class: 'playlist-list', id: 'playlists' }, ...lists.map((l) => el('li', {}, el('button', {
        type: 'button', class: 'pick', 'data-playlist': l.name, 'aria-pressed': String(l.id === selected),
        onclick: () => { selected = l.id; renaming = false; playlists(); },
      }, icon('list'), el('span', {}, l.name, el('small', {}, t('music.count', { count: l.count }))))))),
      create);
    if (!list) {
      body.replaceChildren(el('div', { class: 'playlists' }, chooser, empty('list', t('playlist.empty'))));
      return;
    }
    const playFrom = async (item) => {
      const next = await call('play_playlist', { id: list.id, item });
      if (next) context.player.apply(next);
    };
    const change = async (command, args) => {
      if (await call(command, args) !== undefined) playlists();
    };
    const newName = el('input', { type: 'text', id: 'rename-to', maxLength: 100, value: list.name, 'aria-label': t('playlist.newName') });
    const header = renaming
      ? el('form', { class: 'add-row', onsubmit: once(async () => {
        if (await call('rename_playlist', { id: list.id, name: newName.value }) === undefined) return;
        renaming = false;
        playlists();
      }) }, el('label', { class: 'field' }, el('span', {}, t('playlist.newName')), newName),
      el('button', { type: 'submit', class: 'btn primary', id: 'rename-save' }, t('playlist.save')),
      el('button', { type: 'button', class: 'btn ghost', onclick: () => { renaming = false; playlists(); } }, t('action.cancel')))
      : el('div', { class: 'now' },
        cover(context, lines.find((l) => l.song)?.song ?? null, 512, 'cover-large'),
        el('div', { class: 'grow' },
          el('div', { id: 'playlist-title' }, el('h2', {}, list.name), el('p', { class: 'meta' }, t('music.count', { count: list.count }))),
          el('div', { class: 'actions' },
            Object.assign(button('play-playlist', 'play', t('viewer.play'), () => playFrom(null), 'primary'), { disabled: !lines.some((l) => l.song) }),
            button('rename', 'edit', t('playlist.rename'), async () => { renaming = true; await playlists(); document.getElementById('rename-to')?.focus(); }),
            button('delete', 'trash', t('playlist.delete'), () => context.actions.confirm({
              title: t('playlist.deleteTitle'),
              text: t('playlist.deleteText', { name: list.name }),
              ok: t('playlist.delete'),
              run: () => { selected = null; change('delete_playlist', { id: list.id }); },
            })))));
    const current = context.player.state?.playlist === list.id ? context.player.state?.track?.id : null;
    body.replaceChildren(el('div', { class: 'playlists' }, chooser, el('section', { class: 'stack' }, header,
      el('ul', { class: 'songs', id: 'playlist' }, ...lines.map((item, index) => line(context, item.song, index, [
        control(`up-${index}`, 'up', t('playlist.up'), () => change('move_in_playlist', { item: item.id, down: false })),
        control(`down-${index}`, 'lower', t('playlist.down'), () => change('move_in_playlist', { item: item.id, down: true })),
        control(`remove-${index}`, 'x', t('playlist.remove'), () => change('remove_from_playlist', { item: item.id })),
      ], { name: item.name, current: item.song && item.song.id === current, onPlay: () => item.song && playFrom(item.id) }))),
      el('p', { class: 'meta' }, t('playlist.help')))));
  }

  async function now() {
    const mine = ++ticket;
    const queue = await read('get_queue');
    const state = context.player.state;
    if (!queue || mine !== ticket) return;
    if (!state?.track) {
      body.replaceChildren(empty('music', t('player.nothing')));
      return;
    }
    const { track } = state;
    body.replaceChildren(
      el('section', { class: 'now' },
        cover(context, track, 1024, 'cover-large'),
        el('div', { class: 'grow' },
          el('div', {},
            el('h2', { id: 'now-title' }, track.title),
            el('p', {}, track.artist),
            el('p', { class: 'meta' }, [track.album, track.duration_ms && clock(track.duration_ms / 1000)].filter(Boolean).join(' · '))),
          context.player.modes((stop) => { stopModes?.(); stopModes = stop; }))),
      el('section', { class: 'media-group' }, el('h2', {}, t('player.queue')),
        el('ul', { class: 'songs', id: 'queue' }, ...queue.map((song, index) => line(context, song, index, [
          control(`queue-play-${index}`, 'play', t('viewer.play'), () => context.player.command('select', index)),
          control(`queue-remove-${index}`, 'x', t('player.remove'), () => context.player.command('remove', index)),
        ], { current: index === state.index, onPlay: () => context.player.command('select', index) })))));
  }

  const draw = { songs, playlists, now }[tab];
  draw();
  revision = context.index?.status.revision ?? null;
  redraw = draw;
  // La vue suit la piste et la file, sans se redessiner à chaque seconde.
  context.onLeave(() => stopModes?.());
  context.onLeave(context.player.watch((state) => {
    const signature = `${state.track?.id}-${state.index}-${state.revision}`;
    if (seen && seen !== signature && !renaming) draw();
    seen = signature;
  }));
  return [host];
}

function update(context) {
  const next = context.index?.status.revision ?? null;
  // Une saisie en cours n’est pas effacée.
  if (next === revision || renaming || document.activeElement?.matches?.('input')) return;
  revision = next;
  redraw?.();
}

export default { id: 'music', icon: 'music', render, update };
