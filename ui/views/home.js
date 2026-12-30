import { el } from '../components/dom.js';
import { badge } from '../components/states.js';
import { t } from '../i18n.js';

// Seuls « Paramètres et emplacements » existent ; le reste est annoncé comme tel.
const MODULES = [
  ['module.settings', true],
  ['module.indexing', false],
  ['module.images', false],
  ['module.videos', false],
  ['module.music', false],
];

export default {
  id: 'home',
  icon: 'home',
  render: ({ state, navigate }) => {
    const active = state.roots.filter((root) => root.enabled && root.available).length;
    return [
      el('section', { class: 'card stagger' },
        el('h2', {}, t('home.locations')),
        el('p', {}, t('home.locationsCount', { active, total: state.roots.length })),
        el('div', { class: 'actions' }, el('button', { type: 'button', class: 'btn primary', onclick: () => navigate('settings') }, t('action.openSettings')))),
      el('section', { class: 'card stagger' },
        el('h2', {}, t('home.modules')),
        el('ul', { class: 'list' }, ...MODULES.map(([key, ready]) => el('li', {},
          el('span', { class: 'grow' }, t(key)),
          ready ? badge('success', t('home.ready')) : badge('warning', t('state.unavailable')))))),
    ];
  },
};
