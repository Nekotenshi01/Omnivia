// Présentation commune d’un emplacement (albums et paramètres).
import { el } from '../components/dom.js';
import { badge } from '../components/states.js';
import { t } from '../i18n.js';

export const rootText = (root) => el('span', { class: 'grow' }, root.display, el('small', {}, t(`origin.${root.origin}`)));

export function rootStatus(root) {
  if (!root.enabled) return badge('', t('state.disabled'));
  if (root.excluded) return badge('warning', t('state.excluded'));
  return root.available ? badge('success', t('state.available')) : badge('error', t('state.missing'));
}
