// Musique : les pistes, les playlists et la liste de lecture.
import { el, icon } from '../components/dom.js';
import { enqueue, isPriority, playlistDialog, songMenu } from '../components/actions.js';
import { cover, playlistCover } from '../components/dock.js';
import { once } from '../components/dialog.js';
import { excerptOf, toggleExcerpt, watchExcerpt } from '../components/excerpt.js';
import { clock, control } from '../components/player.js';
import { spectrum } from '../components/spectrum.js';
import { badge, empty } from '../components/states.js';
import { segmented } from '../components/tiles.js';
import { named, t } from '../i18n.js';

const TABS = ['songs', 'playlists', 'now'];
let tab = 'songs';
let pages = 1;
let selected = null;
// « Lecture en cours » montre la file d’attente ou la liste ; sans choix, la file si elle existe.
let shown = null;
// Champ de renommage ouvert.
let renaming = false;
// Nom de playlist en cours de saisie : un changement de morceau ne l’efface pas.
let draft = '';
// Redessine la vue ouverte quand l’analyse change ce qu’elle montre.
let redraw = null;
let revision = null;

export const currentTab = () => tab;

/** Onglet à montrer à la prochaine ouverture. */
export function showTab(name) {
  tab = name;
}

/** Une piste. Un clic sur la ligne la lit ; `id` nomme son titre, qui est le bouton du clavier. */
const line = (context, song, actions, { id, current = false, onPlay, name, menu, prior = false } = {}) => {
  const label = song?.title ?? name;
  const playing = current && context.player.state?.state === 'playing';
  const act = current ? () => context.player.command('toggle') : onPlay;
  return el(
    'li',
    {
      class: current ? 'song is-current' : 'song',
      'data-name': label,
      ...(song && act ? { onclick: ({ target }) => { if (!target.closest('.actions, .song-title')) act(); } } : {}),
      ...(menu ? { oncontextmenu: menu } : {}),
    },
    cover(context, song, 256, 'cover-mini', current ? context.player.position() : 0),
    el('span', { class: 'song-name' },
      song && act
        ? el('button', { type: 'button', class: 'song-title', id, 'aria-label': named(t(playing ? 'viewer.pause' : 'viewer.play'), label), ...(current ? { 'aria-current': 'true' } : {}), onclick: once(async () => act()) }, label)
        : el('b', {}, label),
      prior && el('span', { class: 'badge is-info' }, icon('priority'), t('priority.badge')),
      current && spectrum('music')),
    song ? el('span', { class: 'meta artist' }, [song.artist, song.album].filter(Boolean).join(' · ')) : el('span', { class: 'missing' }, badge('error', t('playlist.missing'))),
    el('span', { class: 'meta time' }, song?.duration_ms ? clock(song.duration_ms / 1000) : ''),
    el('span', { class: 'actions' }, ...actions.filter(Boolean).map((action) => {
      // Le nom dit de quelle piste il s’agit ; l’infobulle reste courte.
      action.setAttribute('aria-label', named(action.dataset.tip, label));
      return action;
    })),
  );
};

const button = (id, iconName, label, onclick, kind = '') => el('button', { type: 'button', class: `btn ${kind}`.trim(), id, onclick: once(async () => onclick()) }, icon(iconName), label);

function render(context) {
  const host = el('div', { class: 'stack' });
  const body = el('div', { class: 'stack' });
  let ticket = 0;
  // Piste, liste et file affichées : un changement redessine la vue.
  const sign = (state) => state && [state.track?.id, state.index, state.revision, state.state === 'playing', state.waiting, ...state.priority].join('-');
  let seen = sign(context.player.state);
  // Le panneau des modes suit le lecteur ; un seul à la fois.
  let stopModes = null;

  const tabs = el('div', { class: 'tabs', role: 'tablist', 'aria-label': t('nav.music') },
    ...TABS.map((name) => el('button', {
      type: 'button', class: name === tab ? 'tab is-active' : 'tab', role: 'tab', id: `tab-${name}`, 'data-view': name, tabIndex: name === tab ? 0 : -1, 'aria-selected': String(name === tab),
      onclick: () => { tab = name; renaming = false; context.rerender(); },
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
    const next = await call('play_songs', { ids: null, start: null, shuffle: null, ...args });
    if (next) context.player.apply(next);
  };

  const pressed = (node, on) => { node.setAttribute('aria-pressed', String(on)); return node; };
  const wide = (node) => { node.classList.add('wide-only'); return node; };
  const queueButton = (song) => wide(control(`enqueue-${song.id}`, 'queue', t('queue.add'), () => enqueue(context, song)));
  const priorityButton = (song) => {
    const on = isPriority(context, song.id);
    return pressed(wide(control(`priority-${song.id}`, 'priority', t(on ? 'priority.off' : 'priority.on'), () => context.player.send('toggle_priority', { id: song.id }))), on);
  };
  const excerptButton = (song) => {
    const on = excerptOf() === song.id;
    return pressed(wide(control(`excerpt-${song.id}`, on ? 'stop' : 'excerpt', t(on ? 'music.excerptStop' : 'music.excerpt'), () => toggleExcerpt(context, song))), on);
  };
  const menu = (song, onPlay) => (event) => songMenu(context, song, event, { play: onPlay, done: () => redraw() });

  async function songs() {
    const mine = ++ticket;
    const page = await read('get_songs', { pages });
    if (!page || mine !== ticket) return;
    if (!page.total) {
      body.replaceChildren(empty('music', t('library.empty'), el('button', { type: 'button', class: 'btn', onclick: () => context.navigate('settings') }, t('action.openSettings'))));
      return;
    }
    const ids = page.items.map((song) => song.id);
    const current = context.player.state?.track?.id;
    context.header({
      subtitle: t('music.count', { count: page.total }),
      actions: [
        button('play-all', 'play', t('music.playAll'), () => play({ shuffle: 'off' }), 'primary'),
        button('play-random', 'shuffle', t('music.shuffleAll'), () => play({ shuffle: 'random' })),
      ],
    });
    body.replaceChildren(
      el('ul', { class: 'songs', id: 'songs' }, ...page.items.map((song, index) => {
        const onPlay = () => play({ ids, start: index });
        return line(context, song, [
          queueButton(song),
          priorityButton(song),
          excerptButton(song),
          control(`add-${song.id}`, 'plus', t('playlist.addTo'), () => playlistDialog(context, [song.id])),
          control(`sheet-${song.id}`, 'info', t('media.information'), () => context.openMedia(song.id)),
        ], { id: `play-${song.id}`, current: song.id === current, onPlay, menu: menu(song, onPlay), prior: isPriority(context, song.id) });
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
        playlistCover(context, list, lines.find((l) => l.song)?.song, 512, 'cover-large'),
        el('div', { class: 'grow' },
          el('div', { id: 'playlist-title' }, el('h2', {}, list.name), el('p', { class: 'meta' }, t('music.count', { count: list.count }))),
          el('div', { class: 'actions' },
            Object.assign(button('play-playlist', 'play', t('viewer.play'), () => playFrom(null), 'primary'), { disabled: !lines.some((l) => l.song) }),
            button('rename', 'edit', t('playlist.rename'), async () => { renaming = true; await playlists(); document.getElementById('rename-to')?.focus(); }),
            button('playlist-cover', 'image', t(list.cover ? 'artwork.change' : 'artwork.choose'), async () => { if (await call('choose_playlist_cover', { id: list.id })) playlists(); }),
            list.cover && button('playlist-cover-remove', 'x', t('artwork.remove'), () => change('remove_playlist_cover', { id: list.id })),
            button('delete', 'trash', t('playlist.delete'), () => context.actions.confirm({
              title: t('playlist.deleteTitle'),
              text: t('playlist.deleteText', { name: list.name }),
              ok: t('playlist.delete'),
              run: () => { selected = null; change('delete_playlist', { id: list.id }); },
            })))));
    const current = context.player.state?.playlist === list.id ? context.player.state?.track?.id : null;
    body.replaceChildren(el('div', { class: 'playlists' }, chooser, el('section', { class: 'stack' }, header,
      el('ul', { class: 'songs', id: 'playlist' }, ...lines.map((item, index) => {
        const onPlay = () => playFrom(item.id);
        return line(context, item.song, [
          control(`up-${index}`, 'up', t('playlist.up'), () => change('move_in_playlist', { item: item.id, down: false })),
          control(`down-${index}`, 'lower', t('playlist.down'), () => change('move_in_playlist', { item: item.id, down: true })),
          control(`remove-${index}`, 'x', t('playlist.remove'), () => change('remove_from_playlist', { item: item.id })),
        ], {
          id: `playlist-play-${index}`, name: item.name, current: !!item.song && item.song.id === current, onPlay,
          menu: item.song && menu(item.song, onPlay), prior: !!item.song && isPriority(context, item.song.id),
        });
      })),
      el('p', { class: 'meta' }, t('playlist.help')))));
  }

  async function now() {
    const mine = ++ticket;
    const [queue, lists] = await Promise.all([read('get_queue'), read('get_playlists')]);
    const { player } = context;
    const { state } = player;
    if (!queue || !lists || mine !== ticket) return;
    const { tracks, waiting } = queue;
    if (!state?.track && !waiting.length) {
      body.replaceChildren(empty('music', t('player.nothing')));
      return;
    }
    const track = state?.track;
    const listName = lists.find((l) => l.id === state?.playlist)?.name;
    const view = shown ?? (waiting.length ? 'waiting' : 'list');
    const pick = segmented([['waiting', t('queue.title', { count: waiting.length })], ['list', listName ? t('queue.playlist', { name: listName }) : t('player.queue')]], view,
      (value) => { shown = value; now(); }, { id: 'queue-choice', label: t('player.queue') });
    const waitingList = () => (waiting.length
      ? el('ul', { class: 'songs', id: 'waiting' }, ...waiting.map((song, index) => {
        const onPlay = () => player.command('play_waiting', index);
        return line(context, song, [
          priorityButton(song),
          control(`waiting-remove-${index}`, 'x', t('queue.remove'), () => player.command('dequeue', index)),
        ], { id: `waiting-play-${index}`, onPlay, menu: menu(song, onPlay), prior: song.priority });
      }))
      : empty('queue', t('queue.empty')));
    const trackList = () => el('ul', { class: 'songs', id: 'queue' }, ...tracks.map((song, index) => {
      const onPlay = () => player.command('select', index);
      return line(context, song, [
        priorityButton(song),
        control(`queue-remove-${index}`, 'x', t('player.remove'), () => player.command('remove', index)),
      ], { id: `queue-play-${index}`, current: index === state.index, onPlay, menu: menu(song, onPlay), prior: isPriority(context, song.id) });
    }));
    body.replaceChildren(
      track ? el('section', { class: 'now' },
        cover(context, track, 1024, 'cover-large', player.position()),
        el('div', { class: 'grow' },
          el('div', {},
            el('h2', { id: 'now-title' }, track.title),
            el('p', {}, track.artist),
            el('p', { class: 'meta' }, [track.album, track.duration_ms && clock(track.duration_ms / 1000)].filter(Boolean).join(' · '))),
          spectrum('music', 'is-large'),
          player.modes((stop) => { stopModes?.(); stopModes = stop; }))) : '',
      el('section', { class: 'media-group' },
        el('div', { class: 'section-head' }, pick, view === 'waiting' && waiting.length > 0 && button('clear-waiting', 'x', t('queue.clear'), () => player.command('clear_waiting'), 'ghost')),
        view === 'waiting' ? el('p', { class: 'meta' }, t('queue.help')) : '',
        view === 'waiting' ? waitingList() : trackList()));
  }

  const draw = { songs, playlists, now }[tab];
  redraw = draw;
  draw();
  revision = context.index?.status.revision ?? null;
  // La vue suit la piste et la file, sans se redessiner à chaque seconde.
  context.onLeave(() => stopModes?.());
  context.onLeave(watchExcerpt(() => { if (!renaming) draw(); }));
  context.onLeave(context.player.watch((state) => {
    const signature = sign(state);
    if (seen !== signature && !renaming) draw();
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
