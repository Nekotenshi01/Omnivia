// Les mêmes gestes partout : clic droit, barre de la visionneuse, fiche.
import { faultText } from './faults.js';
import { el, icon } from './dom.js';
import { closeDialog, dialogButton, once, openDialog } from './dialog.js';
import { deleteDialog, moveDialog, shareDialog } from './files.js';
import { excerptOf, toggleExcerpt } from './excerpt.js';
import { openMenu } from './menu.js';
import { t } from '../i18n.js';

/** Retoucher, imprimer, partager, déplacer et supprimer. `gone` : le fichier n’est plus là. */
export function fileActions(context, file, { moved = () => {}, gone = () => {} } = {}) {
  // Ouvert depuis Windows sans être dans la bibliothèque : rien à y gérer.
  if (file.id < 0) return [];
  const image = file.media === 'image';
  return [
    image && { id: 'edit', icon: 'edit', label: t('files.edit'), run: () => context.openTool('edit', file.id, file.modified) },
    image && { id: 'print', icon: 'print', label: t('files.print'), run: () => context.openTool('print', file.id, file.modified) },
    { id: 'share', icon: 'share', label: t('files.share'), run: () => shareDialog(context, [file.id]) },
    { id: 'move', icon: 'folder', label: t('files.move'), run: () => moveDialog(context, [file.id], file.name, (result) => (result.done ? moved() : null)) },
    { id: 'delete', icon: 'trash', label: t('files.delete'), danger: true, run: () => deleteDialog(context, [file.id], { name: file.name }, (result, kept) => (result.done ? (kept ? moved() : gone()) : null)) },
  ].filter(Boolean);
}

async function favoriteItem(context, id, done) {
  const on = await context.invoke('get_favorite', { id }).catch(() => null);
  if (on === null) return null;
  return {
    id: 'favorite', icon: 'star', label: t(on ? 'favorites.remove' : 'favorites.add'),
    run: async () => { if (await context.actions.call('set_favorite', { id, on: !on }) !== undefined) done(); },
  };
}

/** Choisir ou retirer la pochette d’une musique ou d’une vidéo. */
export function artworkItems(context, id, done) {
  const change = async (command) => {
    const answer = await context.actions.call(command, { id });
    if (!answer && answer !== null) return;
    await context.refreshState();
    done();
  };
  return [
    { id: 'artwork', icon: 'image', label: t(context.artwork(id) ? 'artwork.change' : 'artwork.choose'), run: () => change('choose_artwork') },
    context.artwork(id) && { id: 'artwork-remove', icon: 'x', label: t('artwork.remove'), run: () => change('remove_artwork') },
  ].filter(Boolean);
}

/** Clic droit sur une image ou une vidéo. `done` recharge la vue. */
export async function mediaMenu(context, file, event, { done = () => {}, gone = done } = {}) {
  event.preventDefault();
  if (file.id < 0) return;
  const at = { target: event.target, clientX: event.clientX, clientY: event.clientY };
  const favorite = await favoriteItem(context, file.id, done);
  if (!context.isCurrent()) return;
  const all = fileActions(context, file, { moved: done, gone });
  openMenu(at, file.name, [
    favorite,
    ...all.filter((one) => one.id !== 'delete'),
    ...(file.media === 'video' ? artworkItems(context, file.id, done) : []),
    '-',
    all.find((one) => one.id === 'delete'),
  ]);
}

/** Clic droit sur une vignette, quel que soit son type. */
export const fileMenu = (context, file, done) => (event) => (file.media === 'audio'
  ? songMenu(context, { ...file, title: file.title ?? file.name }, event, { play: () => context.player.send('play_songs', { ids: [file.id], start: 0, shuffle: null }), done })
  : mediaMenu(context, file, event, { done }));

/** Clic droit sur une musique. */
export async function songMenu(context, song, event, { play, done = () => {} }) {
  event.preventDefault();
  if (song.id < 0) return;
  const at = { target: event.target, clientX: event.clientX, clientY: event.clientY };
  const favorite = await favoriteItem(context, song.id, done);
  if (!context.isCurrent()) return;
  const file = { id: song.id, name: song.name ?? song.title, modified: song.modified, media: 'audio' };
  const all = fileActions(context, file, { moved: done, gone: done });
  openMenu(at, song.title ?? song.name, [
    play && { id: 'play', icon: 'play', label: t('viewer.play'), run: play },
    { id: 'enqueue', icon: 'queue', label: t('queue.add'), run: () => enqueue(context, song) },
    { id: 'priority', icon: 'priority', label: t(isPriority(context, song.id) ? 'priority.off' : 'priority.on'), run: () => context.player.send('toggle_priority', { id: song.id }) },
    { id: 'playlist', icon: 'plus', label: t('playlist.addTo'), run: () => playlistDialog(context, [song.id]) },
    { id: 'excerpt', icon: excerptOf() === song.id ? 'stop' : 'excerpt', label: t(excerptOf() === song.id ? 'music.excerptStop' : 'music.excerpt'), run: () => toggleExcerpt(context, song) },
    favorite,
    ...artworkItems(context, song.id, done),
    { id: 'sheet', icon: 'info', label: t('media.information'), run: () => context.openMedia(song.id) },
    '-',
    ...all,
  ]);
}

export const isPriority = (context, id) => !!context.player.state?.priority?.includes(id);

export async function enqueue(context, song) {
  if (await context.player.send('enqueue', { ids: [song.id] })) context.actions.notify(t('queue.added', { name: song.title ?? song.name }));
}

/** Ajoute à une playlist ; la première se crée ici même. */
export async function playlistDialog(context, files, done = () => {}) {
  const lists = await context.actions.call('get_playlists');
  if (!lists || !context.isCurrent()) return;
  const problem = el('div', { 'aria-live': 'polite' });
  const add = async (id, name) => {
    closeDialog();
    if (await context.actions.call('add_to_playlist', { id, files }) === undefined) return;
    context.actions.notify(t('playlist.added', { name }));
    done();
  };
  const name = el('input', { type: 'text', id: 'new-playlist', maxLength: 100, autocomplete: 'off' });
  const form = el('form', { class: 'add-row', onsubmit: once(async () => {
    let id;
    try {
      id = await context.invoke('create_playlist', { name: name.value });
    } catch (code) {
      problem.replaceChildren(el('p', { class: 'meta' }, faultText(code)));
      return;
    }
    await add(id, name.value.trim());
  }) }, el('label', { class: 'field' }, el('span', {}, t(lists.length ? 'playlist.new' : 'playlist.newName')), name),
  el('button', { type: 'submit', class: 'btn primary', id: 'create-and-add' }, t('playlist.create')));
  openDialog(t(lists.length ? 'playlist.addTo' : 'playlist.new'),
    lists.length ? null : el('p', { class: 'meta' }, t('playlist.first')),
    lists.length ? el('ul', { class: 'folders', id: 'choose-playlist' }, ...lists.map((list) => el('li', {}, el('button', {
      type: 'button', class: 'pick', 'data-playlist': list.name, onclick: once(() => add(list.id, list.name)),
    }, icon('list'), el('span', {}, list.name, el('small', {}, t('music.count', { count: list.count }))))))) : null,
    form,
    problem,
    el('div', { class: 'modal-actions' }, dialogButton(t('action.cancel'), closeDialog, 'ghost')));
}
