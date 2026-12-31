import { el } from '../components/dom.js';
import { analysisCard } from './analysis.js';
import { t } from '../i18n.js';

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
    ];
  },
};
