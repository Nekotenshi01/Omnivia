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

export const dialogButton = (label, onclick, kind = '', id) => el('button', { type: 'button', class: `btn ${kind}`.trim(), id: id ?? '', onclick }, label);
