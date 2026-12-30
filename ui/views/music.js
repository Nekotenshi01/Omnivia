// Musique : les pistes, les playlists et la liste de lecture.
import { el } from '../components/dom.js';
import { cover } from '../components/dock.js';
import { clock, control } from '../components/player.js';
import { empty } from '../components/states.js';
import { t } from '../i18n.js';

const TABS = ['songs', 'playlists', 'now'];
let tab = 'songs';
let pages = 1;
let selected = null;
// Piste dont on choisit la playlist, et champ de renommage ouvert.
let adding = null;
let renaming = false;
// Redessine la vue ouverte quand l’analyse change ce qu’elle montre.
let redraw = null;
let revision = null;

/** Onglet à montrer à la prochaine ouverture. */
export function showTab(name) {
  tab = name;
}

const line = (context, song, index, actions, { current = false, onPlay, name } = {}) => el(
  'li',
  { class: current ? 'song is-current' : 'song', 'data-name': song?.title ?? name, ondblclick: onPlay },
  cover(context, song),
  el('span', { class: 'who' },
    el('b', {}, song?.title ?? name),
    el('small', { class: 'meta' }, song ? [song.artist, song.album].filter(Boolean).join(' · ') : t('playlist.missing'))),
  el('span', { class: 'grow' }),
  el('span', { class: 'meta' }, song?.duration_ms ? clock(song.duration_ms / 1000) : ''),
  ...actions,
);

function render(context) {
  const host = el('div', { class: 'stack' });
  const body = el('div', { class: 'stack' });
  let ticket = 0;
  let seen = '';

  const tabs = el('div', { class: 'tabs', role: 'tablist' },
    ...TABS.map((name) => el('button', {
      type: 'button', class: name === tab ? 'tab is-active' : 'tab', role: 'tab', id: `tab-${name}`, 'aria-selected': String(name === tab),
      onclick: () => { tab = name; adding = null; renaming = false; context.rerender(); },
    }, t(`music.tab.${name}`))),
    el('i', { class: 'tab-indicator' }));
  host.append(tabs, body);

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
    const choices = (song) => el('li', { class: 'choices' },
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
    body.replaceChildren(el('section', { class: 'card' },
      el('p', { class: 'meta', role: 'status' }, t('library.count', { count: page.total })),
      el('div', { class: 'player-row start' },
        el('button', { type: 'button', class: 'btn primary', id: 'play-all', onclick: () => play({ shuffle: false }) }, t('music.playAll')),
        el('button', { type: 'button', class: 'btn', id: 'play-random', onclick: () => play({ shuffle: true }) }, t('music.shuffleAll'))),
      el('ul', { class: 'songs', id: 'songs' }, ...page.items.flatMap((song, index) => {
        const start = () => play({ ids, start: index });
        const row = line(context, song, index, [
          control(`play-${song.id}`, 'play', t('viewer.play'), start),
          control(`add-${song.id}`, 'plus', t('playlist.addTo'), () => { adding = adding === song.id ? null : song.id; songs(); }),
          control(`sheet-${song.id}`, 'info', t('media.information'), () => context.openMedia(song.id)),
        ], { current: song.id === current, onPlay: start });
        return adding === song.id ? [row, choices(song)] : [row];
      })),
      page.items.length < page.total && el('div', { class: 'actions' },
        el('button', { type: 'button', class: 'btn', onclick: () => { pages += 1; songs(); } }, t('albums.more', { shown: page.items.length, total: page.total })))));
  }

  async function playlists() {
    const mine = ++ticket;
    const lists = await read('get_playlists');
    if (!lists || mine !== ticket) return;
    const list = lists.find((l) => l.id === selected) ?? lists[0] ?? null;
    selected = list?.id ?? null;
    const lines = list ? await read('get_playlist', { id: list.id }) : [];
    if (!lines || mine !== ticket) return;
    const name = el('input', { type: 'text', class: 'input', id: 'playlist-name', maxLength: 100, 'aria-label': t('playlist.newName'), placeholder: t('playlist.newName') });
    const create = el('form', { class: 'player-row start', onsubmit: async (event) => {
      event.preventDefault();
      const id = await call('create_playlist', { name: name.value });
      if (id === undefined) return;
      selected = id;
      renaming = false;
      playlists();
    } }, name, el('button', { type: 'submit', class: 'btn primary', id: 'create' }, t('playlist.create')));
    const chooser = el('section', { class: 'card' }, el('h2', {}, t('music.tab.playlists')), create,
      el('div', { class: 'player-row start', id: 'playlists' }, ...lists.map((l) => el('button', {
        type: 'button', class: l.id === selected ? 'btn primary' : 'btn', 'data-playlist': l.name, 'aria-pressed': String(l.id === selected),
        onclick: () => { selected = l.id; renaming = false; playlists(); },
      }, l.name))));
    if (!list) {
      body.replaceChildren(chooser);
      return;
    }
    const playFrom = async (item) => {
      const next = await call('play_playlist', { id: list.id, item });
      if (next) context.player.apply(next);
    };
    const change = async (command, args) => {
      if (await call(command, args) !== undefined) playlists();
    };
    const newName = el('input', { type: 'text', class: 'input grow', id: 'rename-to', maxLength: 100, value: list.name, 'aria-label': t('playlist.newName') });
    const header = renaming
      ? el('form', { class: 'player-row start', onsubmit: async (event) => {
        event.preventDefault();
        if (await call('rename_playlist', { id: list.id, name: newName.value }) === undefined) return;
        renaming = false;
        playlists();
      } }, newName,
      el('button', { type: 'submit', class: 'btn primary', id: 'rename-save' }, t('playlist.save')),
      el('button', { type: 'button', class: 'btn ghost', onclick: () => { renaming = false; playlists(); } }, t('action.cancel')))
      : el('div', { class: 'player-row start' },
        el('h3', { class: 'grow', id: 'playlist-title' }, t('playlist.title', { name: list.name, count: list.count })),
        el('button', { type: 'button', class: 'btn', id: 'play-playlist', disabled: !lines.some((l) => l.song), onclick: () => playFrom(null) }, t('viewer.play')),
        el('button', { type: 'button', class: 'btn', id: 'rename', onclick: () => { renaming = true; playlists(); } }, t('playlist.rename')),
        el('button', { type: 'button', class: 'btn danger', id: 'delete', onclick: () => context.actions.confirm({
          title: t('playlist.deleteTitle'),
          text: t('playlist.deleteText', { name: list.name }),
          ok: t('playlist.delete'),
          run: () => { selected = null; change('delete_playlist', { id: list.id }); },
        }) }, t('playlist.delete')));
    const current = context.player.state?.playlist === list.id ? context.player.state?.track?.id : null;
    body.replaceChildren(chooser, el('section', { class: 'card' }, header,
      el('ul', { class: 'songs', id: 'playlist' }, ...lines.map((item, index) => line(context, item.song, index, [
        control(`up-${index}`, 'up', t('playlist.up'), () => change('move_in_playlist', { item: item.id, down: false })),
        control(`down-${index}`, 'lower', t('playlist.down'), () => change('move_in_playlist', { item: item.id, down: true })),
        control(`remove-${index}`, 'x', t('playlist.remove'), () => change('remove_from_playlist', { item: item.id })),
      ], { name: item.name, current: item.song && item.song.id === current, onPlay: () => item.song && playFrom(item.id) }))),
      el('p', { class: 'meta' }, t('playlist.help'))));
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
      el('section', { class: 'card' }, el('div', { class: 'now' },
        cover(context, track, 1024, 'cover-large'),
        el('div', {},
          el('h2', { id: 'now-title' }, track.title),
          el('p', {}, track.artist),
          el('p', { class: 'meta' }, [track.album, track.duration_ms && clock(track.duration_ms / 1000)].filter(Boolean).join(' · '))))),
      el('section', { class: 'card' }, el('h3', {}, t('player.queue')),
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
