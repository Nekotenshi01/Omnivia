// Boîte de dialogue à contenu libre (même comportement que la confirmation).
import { el } from './dom.js';

const scrim = () => document.getElementById('dialog');

export function openDialog(title, ...children) {
  const card = document.getElementById('dialog-card');
  card.replaceChildren(el('h2', { id: 'dialog-title' }, title), ...children.filter(Boolean));
  window.DSModal.open('dialog');
}

export const closeDialog = () => { window.DSModal.close(scrim()); };

export const isDialogOpen = () => !scrim().hidden;

/** Un double clic ne doit pas lancer l’action deux fois. */
export const once = (action) => async (event) => {
  const button = event.currentTarget;
  if (button.disabled) return;
  button.disabled = true;
  try { await action(event); } finally { button.disabled = false; }
};

export const dialogButton = (label, onclick, kind = '', id) => el('button', { type: 'button', class: `btn ${kind}`.trim(), id: id ?? '', onclick: once(onclick) }, label);
