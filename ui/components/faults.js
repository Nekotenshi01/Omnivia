// Pages d’erreur : chaque code a son titre, son explication et son image ; chaque type, ses conseils.
import { el, icon } from './dom.js';
import { closeDialog, dialogButton, openDialog } from './dialog.js';
import { t } from '../i18n.js';

/** Type et icône de chaque code renvoyé par l’application. */
export const FAULTS = {
  database: ['library', 'disk'], corrupted: ['library', 'error'], too_new: ['library', 'clock'],
  not_found: ['file', 'search'], file_io: ['file', 'lock'], unreadable: ['file', 'file'], unsupported: ['file', 'x'],
  unsafe_write: ['file', 'edit'], changed: ['file', 'reset'], not_analyzed: ['file', 'clock'], already_root: ['file', 'folder'],
  trash: ['file', 'trash'], last_copy: ['file', 'copy'], bad_image: ['file', 'image'],
  image_unreadable: ['format', 'image'], video_unreadable: ['format', 'film'],
  name_taken: ['input', 'copy'], bad_name: ['input', 'text'], extension_change: ['input', 'file'], name_excluded: ['input', 'lock'],
  playlist_exists: ['input', 'list'], invalid: ['input', 'edit'], bad_date: ['input', 'clock'], bad_margins: ['input', 'square'], bad_copies: ['input', 'copy'],
  root_exists: ['place', 'folder'], root_inside: ['place', 'folder'], root_contains: ['place', 'folder'], known_root: ['place', 'lock'],
  exclusion_exists: ['place', 'folder'], watch: ['place', 'search'],
  no_localsend: ['share', 'share'], share_failed: ['share', 'share'],
  printer_failed: ['print', 'print'], printer_offline: ['print', 'power'],
  player: ['player', 'music'], windows_refused: ['windows', 'sliders'], unexpected: ['unexpected', 'alert'],
};

const know = (code) => (Object.hasOwn(FAULTS, code) ? code : 'unexpected');
export const faultText = (code) => t(`error.${know(code)}`);

/** Corps d’une page d’erreur. `actions` : commandes propres à l’écran. */
function body(code, actions = [], heading = 'h2') {
  const known = know(code);
  const [type, sign] = FAULTS[known];
  return [
    el('div', { class: 'fault-art', 'aria-hidden': 'true' }, icon(sign), el('span', {}, icon('alert'))),
    el('p', { class: 'fault-type' }, t(`fault.type.${type}`)),
    heading && el(heading, {}, t(`fault.${known}`)),
    el('p', {}, faultText(known)),
    el('div', { class: 'fault-help' }, el('b', {}, t('fault.help')), el('ul', {}, ...t(`fault.help.${type}`).split('\n').map((step) => el('li', {}, step)))),
    actions.some(Boolean) && el('div', { class: 'actions' }, ...actions),
    // Un code inconnu est montré tel quel : c’est lui qu’il faut transmettre.
    el('p', { class: 'meta fault-code' }, t('fault.code', { code: String(code).slice(0, 200) })),
  ].filter(Boolean);
}

/** Page affichée à la place d’un écran qui n’a pas pu s’ouvrir. */
export const faultPage = (code, { retry, actions = [], id } = {}) => el('section', {
  class: 'empty fault', role: 'alert', 'data-fault': know(code), 'data-type': FAULTS[know(code)][0], 'data-enter': '', ...(id ? { id } : {}),
}, ...body(code, [retry && el('button', { type: 'button', class: 'btn primary', 'data-retry': '', onclick: retry }, icon('reset'), t('action.retry')), ...actions]));

/** Bandeau d’un geste refusé : l’écran et la saisie restent en place, la page s’ouvre à la demande. */
export const faultBanner = (code, retry) => el('div', { class: 'alert is-error', role: 'alert', 'data-fault': know(code) },
  icon(FAULTS[know(code)][1]),
  el('span', { class: 'grow' }, el('b', {}, t(`fault.${know(code)}`)), el('small', {}, faultText(code))),
  retry ? el('button', { type: 'button', class: 'btn', onclick: retry }, t('action.retry')) : null,
  el('button', { type: 'button', class: 'btn ghost', 'data-more': '', onclick: () => openFault(code) }, t('fault.more')));

function openFault(code) {
  openDialog(t(`fault.${know(code)}`),
    el('div', { class: 'fault', 'data-type': FAULTS[know(code)][0] }, ...body(code, [], null)),
    el('div', { class: 'modal-actions' }, dialogButton(t('action.close'), closeDialog, 'primary', 'fault-close')));
  document.getElementById('fault-close').focus();
}
