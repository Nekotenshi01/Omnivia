// Sélection de plusieurs fichiers dans une grille ; ses gestes sont dans la Capsule.
import { command } from './capsule.js';
import { el, icon } from './dom.js';
import { deleteDialog, moveDialog, shareDialog } from './files.js';
import { t } from '../i18n.js';

export function createSelection(redraw) {
  let active = false;
  const chosen = new Map();
  let latest = null;

  const stop = () => {
    active = false;
    chosen.clear();
    latest.onKey(null);
    redraw();
  };

  function showCapsule() {
    const context = latest;
    const ids = () => [...chosen.keys()];
    const first = () => [...chosen.values()][0];
    const disabled = !chosen.size;
    context.capsule('selection', {
      context: [
        command('select-cancel', 'x', t('action.cancel')),
        el('div', { id: 'selection', role: 'status' }, el('span', { class: 'capsule-title' }, t('files.selected', { count: chosen.size }))),
      ],
      main: [command('select-share', 'share', t('files.share'), { round: true, disabled })],
      tools: [
        command('select-move', 'folder', t('files.move'), { disabled }),
        command('select-delete', 'trash', t('files.delete'), { disabled }),
      ],
    }, {
      'select-cancel': stop,
      'select-share': () => shareDialog(context, ids()),
      'select-move': () => moveDialog(context, ids(), first(), stop),
      'select-delete': () => deleteDialog(context, ids(), { name: first() }, () => stop()),
    });
  }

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
          showCapsule();
        },
      };
    },
    /** Accorde la Capsule à l’état, et rend le bouton « Sélectionner » pour l’en-tête. */
    sync(context, available = true) {
      latest = context;
      if (active && available) {
        showCapsule();
        context.onKey((key) => { if (key !== 'Escape') return false; stop(); return true; });
        return null;
      }
      active = false;
      chosen.clear();
      context.releaseCapsule();
      return available && el('button', { type: 'button', class: 'btn', id: 'select', onclick: () => { active = true; redraw(); } }, icon('check'), t('files.select'));
    },
  };
}
