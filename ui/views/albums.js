// Albums = dossiers physiques, tels quels. Liste de consultation : les vignettes
// et la visionneuse viendront avec les bibliothèques.
import { el } from '../components/dom.js';
import { closeDialog, dialogButton, openDialog } from '../components/dialog.js';
import { createSelection } from '../components/selection.js';
import { date, size } from '../components/format.js';
import { empty } from '../components/states.js';
import { ICONS, tile } from '../components/tiles.js';
import { t } from '../i18n.js';

let folder = null;
let pages = 1;
let shown = '';
let revision = null;
let host = null;
let latest = null;
const selection = createSelection(() => { shown = ''; load(latest); });

/** Fait choisir des fichiers puis les déplace ici, après confirmation. */
async function add(context) {
  const names = await context.actions.call('pick_files');
  if (!names?.length) return;
  const target = folder;
  openDialog(t('files.addTitle', { count: names.length }),
    el('p', {}, names.slice(0, 8).join(', ') + (names.length > 8 ? '…' : '')),
    el('p', { class: 'meta' }, t('files.addHelp')),
    el('div', { class: 'modal-actions' },
      dialogButton(t('action.cancel'), closeDialog, 'ghost'),
      dialogButton(t('files.move'), async () => {
        closeDialog();
        const result = await context.actions.call('import_files', { folder: target });
        if (!result) return;
        const failures = result.failed.map((f) => `${f.name} : ${t(`error.${f.code}`)}`);
        const done = t('files.moved', { count: result.done });
        if (failures.length) context.actions.warn([done, ...failures].join(' '));
        else context.actions.notify(done);
      }, 'primary', 'add-confirm')));
}

/** Dossier à montrer à la prochaine ouverture de la vue. */
export function showFolder(id) {
  folder = id;
  pages = 1;
}

function open(context, id) {
  folder = id;
  pages = 1;
  shown = '';
  load(context);
}

async function load(context) {
  latest = context;
  const target = host;
  let album;
  try {
    album = await context.invoke('get_album', { folder, pages });
  } catch (code) {
    return;
  }
  // La vue a changé pendant la réponse.
  if (target !== host) return;
  // Le dossier ouvert n’existe plus ou ne contient plus de média.
  if (folder !== null && !album.trail.length) { open(context, null); return; }
  const signature = JSON.stringify(album);
  if (signature === shown) return;
  shown = signature;
  target.replaceChildren(...content(context, album));
}

function content(context, { trail, folders, files, total_files: total, custom_cover: custom }) {
  const crumbs = el('div', { class: 'player-row start', id: 'trail' },
    el('button', { type: 'button', class: 'btn', onclick: () => open(context, null) }, t('albums.root')),
    ...trail.map(([id, name]) => el('button', { type: 'button', class: 'btn', onclick: () => open(context, id) }, name)),
    el('span', { class: 'grow' }),
    el('button', { type: 'button', class: 'btn primary', id: 'slideshow-open', onclick: () => context.openSlideshow(folder, trail.at(-1)[1]) }, t('slideshow.open')),
    custom && el('button', {
      type: 'button',
      class: 'btn ghost',
      id: 'auto-cover',
      onclick: async () => { if (await context.actions.call('set_cover', { folder, file: null }) !== undefined) { shown = ''; load(context); } },
    }, t('albums.autoCover')));
  const current = trail.at(-1);
  const album = current && { id: current[0], name: current[1] };
  // Images et vidéos s’ouvrent dans la visionneuse, qui parcourt tout l’album.
  const visual = files.filter((file) => file.media !== 'audio');
  const items = [
    ...folders.map((child) => tile(context, {
      id: child.cover?.[0] ?? null,
      version: child.cover?.[1] ?? 0,
      iconName: 'folder',
      title: child.name,
      lines: [t('albums.count', { count: child.count })],
      onOpen: () => open(context, child.id),
    })),
    ...files.map((file) => tile(context, {
      id: file.media === 'audio' ? null : file.id,
      version: file.modified,
      iconName: ICONS[file.media],
      title: file.name,
      lines: [
        `${size(file.size)} · ${t('albums.modified', { date: date(file.modified) })}`,
        file.state !== 'present' && t(`problem.${file.state === 'online' ? 'online' : 'unreadable'}`),
      ],
      ...selection.tile(file, () => (file.media === 'audio' ? context.openMedia(file.id, album) : context.openViewer(visual, visual.indexOf(file), album))),
    })),
  ];
  if (!items.length) {
    return [empty('folder', t('albums.noMedia'), el('button', { type: 'button', class: 'btn', onclick: () => context.navigate('settings') }, t('action.openSettings')))];
  }
  if (trail.length) crumbs.append(el('button', { type: 'button', class: 'btn', id: 'add-files', onclick: () => add(context) }, t('files.add')));
  return [
    trail.length ? crumbs : null,
    el('section', { class: 'card' }, files.length ? el('div', { class: 'player-row start' }, !selection.active && el('span', { class: 'meta grow' }, t('albums.count', { count: total })), selection.bar(context)) : null, el('ul', { class: 'tiles', id: 'album' }, ...items),
      files.length < total && el('div', { class: 'actions' }, el('button', { type: 'button', class: 'btn', onclick: () => { pages += 1; load(context); } }, t('albums.more', { shown: files.length, total })))),
  ].filter(Boolean);
}

export default {
  id: 'albums',
  icon: 'folder',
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
