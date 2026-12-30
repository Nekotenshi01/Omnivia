// Albums = dossiers physiques, tels quels. Liste de consultation : les vignettes
// et la visionneuse viendront avec les bibliothèques.
import { el, icon } from '../components/dom.js';
import { date, size } from '../components/format.js';
import { empty } from '../components/states.js';
import { t } from '../i18n.js';

const ICONS = { image: 'image', video: 'video', audio: 'music' };

let folder = null;
let pages = 1;
let shown = '';
let revision = null;
let host = null;

function open(context, id) {
  folder = id;
  pages = 1;
  shown = '';
  load(context);
}

async function load(context) {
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

function content(context, { trail, folders, files, total_files: total }) {
  const crumbs = el('div', { class: 'actions', id: 'trail' },
    el('button', { type: 'button', class: 'btn', onclick: () => open(context, null) }, t('albums.root')),
    ...trail.map(([id, name]) => el('button', { type: 'button', class: 'btn', onclick: () => open(context, id) }, name)));
  const rows = [
    ...folders.map((child) => el('li', {},
      icon('folder'),
      el('span', { class: 'grow' }, child.name, el('small', {}, t('albums.count', { count: child.count }))),
      el('button', { type: 'button', class: 'btn', 'data-folder': String(child.id), 'aria-label': t('albums.openNamed', { name: child.name }), onclick: () => open(context, child.id) }, t('albums.open')))),
    ...files.map((file) => el('li', {},
      icon(ICONS[file.media]),
      el('span', { class: 'grow' }, file.name, el('small', {}, [
        size(file.size),
        t('albums.modified', { date: date(file.modified) }),
        file.date_taken && t('albums.taken', { date: file.date_taken }),
        file.state !== 'present' && t(`problem.${file.state === 'online' ? 'online' : 'unreadable'}`),
      ].filter(Boolean).join(' · '))))),
  ];
  if (!rows.length) {
    return [empty('folder', t('albums.noMedia'), el('button', { type: 'button', class: 'btn', onclick: () => context.navigate('settings') }, t('action.openSettings')))];
  }
  return [
    trail.length ? crumbs : null,
    el('section', { class: 'card' }, el('ul', { class: 'list', id: 'album' }, ...rows),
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
