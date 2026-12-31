import { el, icon } from '../components/dom.js';
import { mosaic } from '../components/mosaic.js';
import { size } from '../components/format.js';
import { analysisCard } from './analysis.js';
import { t } from '../i18n.js';

const COUNTS = [['images', 'image', 'images', 'image'], ['videos', 'film', 'videos', 'video'], ['audios', 'music', 'music', 'audio']];

let analysis = null;
let counts = [];
let header = null;

function update({ index }) {
  analysis?.update(index);
  if (!index) return;
  counts.forEach(({ key, value, images }) => { images.update(index); value.textContent = index.summary[key].toLocaleString(document.documentElement.lang); });
  header({ subtitle: t('home.total', { size: size(index.summary.bytes) }) });
}

export default {
  id: 'home',
  icon: 'home',
  update,
  render: (context) => {
    const { state, navigate } = context;
    const active = state.roots.filter((root) => root.enabled && root.available && !root.excluded).length;
    analysis = analysisCard(context);
    header = context.header;
    counts = COUNTS.map(([key, iconName, view, media]) => {
      const images = mosaic(context, media);
      const value = el('span', { class: 'count', 'data-count': key }, '0');
      return { key, value, images, node: el('button', { type: 'button', class: 'tile', onclick: () => navigate(view) }, images.box, icon(iconName), value, el('span', { class: 'meta' }, t(`nav.${view}`))) };
    });
    update(context);
    return [
      el('div', { class: 'tiles home-tiles' }, ...counts.map(({ node }) => node)),
      el('div', { class: 'columns' },
        analysis.node,
        el('section', { class: 'card' },
          el('h2', {}, t('home.locations')),
          el('p', { class: 'meta', id: 'active-roots' }, t('home.locationsCount', { active, total: state.roots.length })),
          el('div', { class: 'actions' }, el('button', { type: 'button', class: 'btn', onclick: () => navigate('settings') }, t('action.openSettings'))))),
    ];
  },
};
