// États communs à tous les modules : chargement, erreur, absence de contenu, indisponible.
import { el, icon } from './dom.js';
import { t } from '../i18n.js';

export const badge = (kind, text) => el(
  'span',
  { class: kind ? `badge is-${kind}` : 'badge' },
  icon(kind === 'success' ? 'check' : kind === 'error' ? 'error' : 'alert'),
  text,
);

export const loading = () => el('div', { class: 'card state', role: 'status', 'aria-busy': 'true' }, icon('clock'), el('p', {}, t('state.loading')));

export const empty = (iconName, message, ...actions) => el('div', { class: 'card state stagger' }, icon(iconName), el('p', {}, message), ...actions);

export const unavailable = (iconName, message, ...actions) => el(
  'div',
  { class: 'card state stagger' },
  icon(iconName),
  badge('warning', t('state.unavailable')),
  el('p', {}, message),
  ...actions,
);

export const banner = (kind, message) => el(
  'div',
  { class: `alert is-${kind}`, role: 'status' },
  icon(kind === 'success' ? 'check' : 'alert'),
  el('span', { class: 'grow' }, message),
);

export const errorBanner = (message, retry) => el(
  'div',
  { class: 'alert is-error', role: 'alert' },
  icon('error'),
  el('span', { class: 'grow' }, message),
  retry ? el('button', { type: 'button', class: 'btn', onclick: retry }, t('action.retry')) : null,
);
