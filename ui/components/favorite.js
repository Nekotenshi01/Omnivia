// Étoile des favoris, dans la visionneuse et sur la fiche.
import { control } from './player.js';
import { t } from '../i18n.js';

/** `on` absent : l’état n’est pas encore connu, le bouton attend `show`. */
export function favoriteButton(context, id, on) {
  let marked = on;
  const node = control('favorite', 'star', '', () => toggle());
  node.classList.add('fav');
  const show = (next) => {
    marked = next;
    const label = t(marked ? 'favorites.remove' : 'favorites.add');
    node.disabled = marked === undefined;
    node.dataset.tip = label;
    node.setAttribute('aria-label', label);
    node.setAttribute('aria-pressed', String(!!marked));
  };
  async function toggle() {
    if (node.disabled) return;
    const next = !marked;
    if (await context.actions.call('set_favorite', { id, on: next }) !== undefined) show(next);
  }
  show(marked);
  return { node, show, toggle };
}
