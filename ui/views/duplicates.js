// Copies exactes. Rien n’est décidé à la place de l’utilisateur.
import { el, icon } from '../components/dom.js';
import { size } from '../components/format.js';
import { empty } from '../components/states.js';
import { ICONS, picture } from '../components/tiles.js';
import { t } from '../i18n.js';
import { confirmEverywhere, confirmLocation } from './trash.js';

const FILTERS = [[null, 'duplicates.open'], ['kept', 'duplicates.kept'], ['ignored', 'duplicates.ignored']];

let filter = null;
let shown = '';
let revision = null;
let host = null;

async function load(context) {
  const target = host;
  const groups = await context.actions.call('get_duplicates', { decision: filter });
  if (!groups || target !== host) return;
  const signature = JSON.stringify([filter, groups]);
  if (signature === shown) return;
  shown = signature;
  target.replaceChildren(
    el('div', { class: 'actions', role: 'group', 'aria-label': t('duplicates.filter') }, ...FILTERS.map(([value, key]) => el('button', {
      type: 'button',
      class: value === filter ? 'btn primary' : 'btn',
      'aria-pressed': String(value === filter),
      'data-filter': value ?? 'open',
      onclick: () => { filter = value; load(context); },
    }, t(key)))),
    ...(groups.length ? groups.map((group) => card(context, group)) : [empty('copy', t('duplicates.none'))]),
  );
}

function card(context, group) {
  const reload = () => { shown = ''; load(context); };
  const decide = async (decision) => {
    if (await context.actions.call('set_decision', { id: group.id, decision }) !== undefined) reload();
  };
  const choice = (key, decision) => el('button', { type: 'button', class: 'btn', 'data-decision': decision ?? 'none', onclick: () => decide(decision) }, t(key));
  return el('section', { class: 'card duplicate' },
    el('h2', {}, t('duplicates.group', { count: group.locations.length, size: size(group.size) })),
    picture(context, group.media === 'audio' ? null : group.id, group.modified, ICONS[group.media]),
    el('ul', { class: 'list' }, ...group.locations.map((location) => el('li', {},
      icon(ICONS[group.media]),
      el('span', { class: 'grow' }, location.path, location.same_physical_file && el('small', {}, t('media.samePhysical'))),
      el('button', { type: 'button', class: 'btn', onclick: () => context.openMedia(location.id) }, t('albums.open')),
      el('button', { type: 'button', class: 'btn icon-only', 'aria-label': `${t('media.trash')} : ${location.path}`, onclick: () => confirmLocation(context, location, reload) }, icon('trash'))))),
    el('div', { class: 'actions' },
      ...(filter === null ? [choice('duplicates.keep', 'kept'), choice('duplicates.ignore', 'ignored')] : [choice('duplicates.review', null)]),
      el('button', { type: 'button', class: 'btn danger', onclick: () => confirmEverywhere(context, group.id, group.locations, reload) }, t('media.trashAll'))));
}

export default {
  id: 'duplicates',
  icon: 'copy',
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
