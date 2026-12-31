// Étoile des favoris, dans la visionneuse et sur la fiche.
import { control } from './player.js';
import { t } from '../i18n.js';

/** État du favori d’un fichier. `on` absent : pas encore connu, le geste attend `set`. */
export function favoriteState(context, id, on, onChange) {
  let marked = on;
  const set = (next) => { marked = next; onChange(); };
  return {
    set,
    get known() { return marked !== undefined; },
    get marked() { return !!marked; },
    get label() { return t(marked ? 'favorites.remove' : 'favorites.add'); },
    async toggle() {
      if (marked === undefined) return;
      const next = !marked;
      if (await context.actions.call('set_favorite', { id, on: next }) !== undefined) set(next);
    },
  };
}

export function favoriteButton(context, id, on) {
  const node = control('favorite', 'star', '', () => state.toggle());
  node.classList.replace('ghost', 'fav');
  const show = () => {
    node.dataset.tip = state.label;
    node.setAttribute('aria-label', t('favorites.mark'));
    node.setAttribute('aria-pressed', String(state.marked));
    node.disabled = !state.known;
  };
  const state = favoriteState(context, id, on, show);
  show();
  return Object.assign(node, { state });
}
