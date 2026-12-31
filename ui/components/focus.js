// Garde le clavier là où il était quand un écran ou une liste se redessine.
const FOCUSABLE = 'button, input, select, textarea, a, summary, [tabindex]';
let last = null;
let mouse = false;

function remember(node) {
  if (node?.closest('.modal-scrim')) return;
  last = node && { node, id: node.id, item: node.dataset.id, playlist: node.dataset.playlist, tag: node.tagName, label: node.getAttribute('aria-label') };
}

function same({ id, item, playlist, tag, label }) {
  if (id) return document.getElementById(id);
  const all = [...document.querySelectorAll(tag)];
  if (playlist) return all.find((node) => node.dataset.playlist === playlist);
  return all.find((node) => item && node.dataset.id === item) ?? all.find((node) => label && node.getAttribute('aria-label') === label);
}

/** Vrai si le dernier geste vient de la souris. */
export const byMouse = () => mouse;

/** Rend le focus à la commande redessinée, sinon à `fallback()`. */
export function restoreFocus(fallback) {
  if (!last || last.node.isConnected || document.activeElement !== document.body) return;
  const found = same(last);
  (found && !found.disabled ? found : fallback?.())?.focus({ preventScroll: true });
}

document.addEventListener('focusin', ({ target }) => {
  // Une boîte ouverte garde le focus, même après un clic dans son texte.
  const open = document.querySelector('.modal-scrim:not([hidden])');
  if (open && !open.contains(target)) open.querySelector('button:not(:disabled), input:not(:disabled)')?.focus();
  else remember(target);
});
document.addEventListener('pointerdown', ({ target }) => { mouse = true; remember(target.closest?.(FOCUSABLE) ?? null); }, true);
document.addEventListener('keydown', ({ key }) => { if (key === 'Tab') mouse = false; }, true);
