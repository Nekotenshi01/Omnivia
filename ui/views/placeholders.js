import { el } from '../components/dom.js';
import { unavailable } from '../components/states.js';
import { t } from '../i18n.js';

const placeholder = (id, iconName) => ({
  id,
  icon: iconName,
  render: () => [unavailable(iconName, t(`${id}.unavailable`))],
});

export const favorites = placeholder('favorites', 'star');
export const recent = placeholder('recent', 'clock');
export const search = {
  id: 'search',
  icon: 'search',
  render: () => [
    el('label', { class: 'field' }, el('span', {}, t('nav.search')), el('input', { type: 'search', disabled: true })),
    unavailable('search', t('search.unavailable')),
  ],
};
