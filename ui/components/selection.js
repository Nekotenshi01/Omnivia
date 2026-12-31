// Sélection de plusieurs fichiers dans une grille.
import { el } from './dom.js';
import { deleteDialog, moveDialog, shareDialog } from './files.js';
import { t } from '../i18n.js';

export function createSelection(redraw) {
  let active = false;
  const chosen = new Map();
  let count = null;
  let buttons = [];

  const refresh = () => {
    if (!count) return;
    count.textContent = t('files.selected', { count: chosen.size });
    buttons.forEach((b) => { b.disabled = !chosen.size; });
  };
  const stop = () => { active = false; chosen.clear(); redraw(); };

  return {
    get active() { return active; },
    /** Oublie la sélection sans redessiner. */
    reset() { active = false; chosen.clear(); },
    /** Propriétés d’une vignette : clic normal ou coche. */
    tile(file, onOpen) {
      if (!active) return { onOpen };
      return {
        selected: chosen.has(file.id),
        onOpen: (event) => {
          if (chosen.has(file.id)) chosen.delete(file.id); else chosen.set(file.id, file.name);
          event.currentTarget.setAttribute('aria-pressed', String(chosen.has(file.id)));
          refresh();
        },
      };
    },
    /** Bouton « Sélectionner », ou la barre d’actions pendant la sélection. */
    bar(context) {
      if (!active) {
        count = null;
        return el('div', { class: 'actions' }, el('button', { type: 'button', class: 'btn', id: 'select', onclick: () => { active = true; redraw(); } }, t('files.select')));
      }
      const ids = () => [...chosen.keys()];
      const done = () => stop();
      const action = (id, label, run, kind = '') => el('button', { type: 'button', class: `btn ${kind}`.trim(), id, onclick: run }, label);
      count = el('span', { class: 'meta grow', role: 'status' });
      buttons = [
        action('select-move', t('files.move'), () => moveDialog(context, ids(), [...chosen.values()][0], done)),
        action('select-share', t('files.share'), () => shareDialog(context, ids())),
        action('select-delete', t('files.delete'), () => deleteDialog(context, ids(), { name: [...chosen.values()][0] }, done), 'danger'),
      ];
      const bar = el('div', { class: 'player-row start grow', id: 'selection' }, count, ...buttons, action('select-cancel', t('action.cancel'), stop, 'ghost'));
      refresh();
      return bar;
    },
  };
}
