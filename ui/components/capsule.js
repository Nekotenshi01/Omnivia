// La Capsule : une par fenêtre, dont le rôle suit la situation (lecture, sélection,
// visionneuse, diaporama). Le design system recopie son contenu : les gestes sont donc
// écoutés ici, et retrouvés par l’identifiant de la commande.
import { el, icon } from './dom.js';

/** Commande de la Capsule. `round` : le geste principal ; `optional` : masquée en fenêtre étroite. */
export const command = (id, iconName, label, { round = false, optional = false, disabled = false, pressed, name = label } = {}) => el('button', {
  type: 'button',
  id,
  class: `btn ${round ? 'round' : 'ghost icon-only'}${optional ? ' optional' : ''}`,
  'data-tip': label,
  'aria-label': name,
  disabled,
  ...(pressed === undefined ? {} : { 'aria-pressed': String(pressed) }),
}, icon(iconName));

export function createCapsule(host) {
  let handlers = {};
  let shown = null;
  let clicked = null;
  host.addEventListener('click', (event) => {
    // Un double clic ne doit pas viser la commande du rôle qui vient d’apparaître.
    if (event.detail > 1 && clicked !== shown) return;
    clicked = shown;
    const button = event.target.closest('button');
    if (button && !button.disabled) handlers[button.id]?.(event);
  });
  ['input', 'change'].forEach((type) => host.addEventListener(type, (event) => handlers[`${event.target.id}:${type}`]?.(event)));

  return {
    host,
    /** `context`, `main` et `tools` : listes de nœuds ; `on` : gestes par identifiant. */
    show(role, { context, main, tools }, on) {
      handlers = on;
      shown = role;
      const content = document.createDocumentFragment();
      content.append(
        el('div', { class: 'capsule-context' }, ...context),
        el('div', { class: 'capsule-main' }, ...main),
        el('div', { class: 'capsule-tools' }, ...tools),
      );
      // Le design system recopie ces nœuds, et la politique de sécurité refuse un style recopié :
      // remplissages et hauteurs se posent après, sur place.
      content.querySelectorAll('[style]').forEach((node) => node.removeAttribute('style'));
      window.DS.capsule(host, role, content);
    },
  };
}
