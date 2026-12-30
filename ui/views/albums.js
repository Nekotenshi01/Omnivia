import { el, icon } from '../components/dom.js';
import { empty, unavailable } from '../components/states.js';
import { t } from '../i18n.js';
import { rootStatus, rootText } from './locations.js';

export default {
  id: 'albums',
  icon: 'folder',
  render: ({ state, navigate }) => {
    const manage = el('button', { type: 'button', class: 'btn', onclick: () => navigate('settings') }, t('action.openSettings'));
    if (!state.roots.length) return [empty('folder', t('albums.empty'), manage)];
    return [
      unavailable('folder', t('albums.unavailable'), manage),
      el('section', { class: 'card stagger' }, el('ul', { class: 'list' }, ...state.roots.map((root) =>
        el('li', {}, icon('folder'), rootText(root), rootStatus(root))))),
    ];
  },
};
