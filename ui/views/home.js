import { el } from '../components/dom.js';
import { badge } from '../components/states.js';
import { analysisCard } from './analysis.js';
import { t } from '../i18n.js';

// Ce qui n’est pas développé est annoncé comme tel.
const MODULES = [
  ['module.settings', true],
  ['module.indexing', true],
  ['module.images', false],
  ['module.videos', false],
  ['module.music', false],
];

let analysis = null;

export default {
  id: 'home',
  icon: 'home',
  update: ({ index }) => analysis?.update(index),
  render: (context) => {
    const { state, navigate } = context;
    const active = state.roots.filter((root) => root.enabled && root.available && !root.excluded).length;
    analysis = analysisCard(context);
    return [
      el('section', { class: 'card stagger' },
        el('h2', {}, t('home.locations')),
        el('p', {}, t('home.locationsCount', { active, total: state.roots.length })),
        el('div', { class: 'actions' }, el('button', { type: 'button', class: 'btn primary', onclick: () => navigate('settings') }, t('action.openSettings')))),
      analysis.node,
      el('section', { class: 'card stagger' },
        el('h2', {}, t('home.modules')),
        el('ul', { class: 'list' }, ...MODULES.map(([key, ready]) => el('li', {},
          el('span', { class: 'grow' }, t(key)),
          ready ? badge('success', t('home.ready')) : badge('warning', t('state.unavailable')))))),
    ];
  },
};
