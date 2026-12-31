// Menu du clic droit. Le menu du navigateur n’a pas de sens ici : il est remplacé partout,
// sauf dans les champs de saisie, où il sert à copier et coller.
import { el, icon } from './dom.js';

let opened = null;

export function closeMenu(restore = true) {
  if (!opened) return;
  const { node, from } = opened;
  opened = null;
  node.remove();
  if (restore && from?.isConnected) from.focus({ preventScroll: true });
}

/** `items` : { id, icon, label, run, danger } ; une entrée fausse est ignorée, `'-'` sépare. */
export function openMenu(event, label, items) {
  closeMenu(false);
  const buttons = items.filter(Boolean).map((item) => (item === '-' ? el('hr') : el('button', {
    type: 'button', class: item.danger ? 'menu-item is-danger' : 'menu-item', role: 'menuitem', id: `menu-${item.id}`, tabIndex: -1,
    onclick: () => { closeMenu(); item.run(); },
  }, icon(item.icon), item.label)));
  const node = el('div', { class: 'menu', role: 'menu', 'aria-label': label }, ...buttons);
  const from = event.target.closest?.('button') ?? event.target.closest?.('.song')?.querySelector('.song-title') ?? document.activeElement;
  document.body.append(node);
  opened = { node, from };
  // Ouvert au clavier, l’évènement n’a pas de position : le menu part de l’élément.
  const anchor = event.target.getBoundingClientRect?.();
  const keyboard = !event.clientX && !event.clientY && anchor;
  const x = keyboard ? anchor.left : event.clientX;
  const y = keyboard ? anchor.bottom : event.clientY;
  const { offsetWidth: width, offsetHeight: height } = node;
  node.style.left = `${Math.max(0, Math.min(x, innerWidth - width))}px`;
  node.style.top = `${Math.max(0, Math.min(y, innerHeight - height))}px`;
  window.DS.animate(node, [{ opacity: 0, transform: 'scale(.96)' }, {}], 120);
  node.querySelector('.menu-item')?.focus();
}

export const isMenuOpen = () => !!opened;

addEventListener('contextmenu', (event) => {
  if (!event.target.closest?.('input:not([type=range]), textarea')) event.preventDefault();
});
addEventListener('pointerdown', ({ target }) => { if (opened && !opened.node.contains(target)) closeMenu(false); }, true);
['resize', 'blur'].forEach((name) => addEventListener(name, () => closeMenu(false)));
addEventListener('wheel', ({ target }) => { if (opened && !opened.node.contains(target)) closeMenu(false); }, { capture: true, passive: true });
// Avant les raccourcis de l’écran : ouvert, le menu garde le clavier.
addEventListener('keydown', (event) => {
  if (!opened) return;
  event.stopPropagation();
  const all = [...opened.node.querySelectorAll('.menu-item')];
  const at = all.indexOf(document.activeElement);
  const next = { ArrowDown: at + 1, ArrowUp: at - 1 + all.length, Home: 0, End: all.length - 1 }[event.key];
  if (next !== undefined) { event.preventDefault(); all[next % all.length].focus(); }
  if (event.key === 'Escape' || event.key === 'Tab') { event.preventDefault(); closeMenu(); }
}, true);
