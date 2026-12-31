// Albums = dossiers physiques, tels quels.
import { faultText } from '../components/faults.js';
import { el, icon } from '../components/dom.js';
import { fileMenu } from '../components/actions.js';
import { closeDialog, dialogButton, openDialog } from '../components/dialog.js';
import { createSelection } from '../components/selection.js';
import { date, size } from '../components/format.js';
import { empty } from '../components/states.js';
import { ICONS, tile } from '../components/tiles.js';
import { named, t } from '../i18n.js';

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
        const failures = result.failed.map((f) => named(f.name, faultText(f.code)));
        const done = t('files.moved', { count: result.done });
        if (failures.length) context.actions.warn([done, ...failures].join(' '));
        else context.actions.notify(done);
      }, 'primary', 'add-confirm')));
}

export const currentFolder = () => folder;

/** Dossier à montrer à la prochaine ouverture de la vue. */
export function showFolder(id) {
  // Le même dossier garde ce qui était déjà affiché, et sa sélection.
  if (id === folder) return;
  folder = id;
  pages = 1;
  selection.reset();
}

// Un autre dossier est un autre écran : en-tête et Capsule repartent de zéro.
const open = (context, id) => context.openAlbum(id);

async function load(context) {
  latest = context;
  const target = host;
  const album = await context.actions.load(target, 'get_album', { folder, pages }, () => load(context));
  // La vue a changé pendant la réponse.
  if (target !== host) return;
  if (!album) { shown = ''; return; }
  // Le dossier ouvert n’existe plus ou ne contient plus de média.
  if (folder !== null && !album.trail.length) {
    if (!context.isCurrent()) return;
    // Un compte rendu affiché survit au changement d’écran.
    const messages = [...document.getElementById('banner').childNodes];
    context.openAlbum(null, { replace: true });
    document.getElementById('banner').replaceChildren(...messages);
    return;
  }
  const signature = JSON.stringify(album);
  if (signature === shown) return;
  shown = signature;
  target.replaceChildren(...content(context, album));
}

/** Dernier dossier d’un chemin : un titre reste un nom. */
const shortName = (name) => name.split(/[\\/]/).filter(Boolean).pop() ?? name;

function content(context, { trail, folders, files, total_files: total, custom_cover: custom }) {
  const current = trail.at(-1);
  const album = current && { id: current[0], name: current[1] };
  const select = selection.sync(context, files.length > 0);
  const button = (id, iconName, label, onclick, kind = '') => el('button', { type: 'button', class: `btn ${kind}`.trim(), id, onclick }, icon(iconName), label);
  if (current) {
    context.header({
      title: shortName(current[1]),
      subtitle: t('albums.count', { count: total }),
      actions: selection.active ? [] : [
        button('slideshow-open', 'play', t('slideshow.open'), () => context.openSlideshow(folder, shortName(current[1])), 'primary'),
        button('add-files', 'plus', t('files.add'), () => add(context)),
        select,
      ],
    });
  }
  // Images et vidéos s’ouvrent dans la visionneuse, qui parcourt tout l’album.
  const visual = files.filter((file) => file.media !== 'audio');
  const reload = () => { shown = ''; load(context); };
  const albums = folders.map((child) => tile(context, {
    id: child.cover?.[0] ?? null,
    key: `album-${child.id}`,
    version: child.cover?.[1] ?? 0,
    iconName: 'folder',
    title: current ? child.name : shortName(child.name),
    data: child.name,
    lines: [t('albums.count', { count: child.count }), !current && child.name],
    onOpen: () => open(context, child.id),
  }));
  const items = files.map((file) => tile(context, {
    id: file.media === 'audio' ? null : file.id,
    key: file.id,
    version: file.modified,
    iconName: ICONS[file.media],
    title: file.name,
    lines: [
      `${size(file.size)} · ${t('albums.modified', { date: date(file.modified) })}`,
      file.state !== 'present' && t(`problem.${file.state === 'online' ? 'online' : 'unreadable'}`),
    ],
    menu: selection.active ? undefined : fileMenu(context, file, reload),
    ...selection.tile(file, (event) => (file.media === 'audio' ? context.openMedia(file.id, album) : context.openViewer(visual, visual.indexOf(file), album, event))),
  }));
  if (!albums.length && !items.length) {
    return [empty('folder', t('albums.noMedia'), el('button', { type: 'button', class: 'btn', onclick: () => context.navigate('settings') }, t('action.openSettings')))];
  }
  const crumb = (label, onclick, here) => el('button', { type: 'button', class: 'btn ghost', onclick, ...(here ? { 'aria-current': 'page' } : {}) }, el('span', {}, label));
  return [
    current && el('nav', { id: 'trail', 'aria-label': t('albums.trail') },
      crumb(t('albums.root'), () => open(context, null)),
      ...trail.flatMap(([id, name], i) => [icon('right'), crumb(shortName(name), () => open(context, id), i === trail.length - 1)]),
      custom && el('span', { class: 'grow' }),
      custom && button('auto-cover', 'reset', t('albums.autoCover'), async () => {
        if (await context.actions.call('set_cover', { folder, file: null }) !== undefined) { shown = ''; load(context); }
      }, 'ghost')),
    el('div', { id: 'album', class: 'stack' },
      albums.length > 0 && el('ul', { class: 'media-grid' }, ...albums),
      items.length > 0 && el('section', { class: 'media-group' },
        albums.length > 0 && el('h2', {}, t('albums.files')),
        el('ul', { class: 'media-grid' }, ...items))),
    files.length < total && el('div', { class: 'actions' }, el('button', { type: 'button', class: 'btn', onclick: () => { pages += 1; load(context); } }, t('albums.more', { shown: files.length, total }))),
  ].filter(Boolean);
}

export default {
  id: 'albums',
  icon: 'album',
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
