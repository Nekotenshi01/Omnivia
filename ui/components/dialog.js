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
const busy = new WeakSet();
export const once = (action) => async (event) => {
  event.preventDefault();
  const source = event.currentTarget;
  if (busy.has(source)) return;
  busy.add(source);
  // « disabled » ferait perdre le focus du clavier.
  source.setAttribute('aria-busy', 'true');
  try { await action(event); } finally { busy.delete(source); source.removeAttribute('aria-busy'); }
};

export const dialogButton = (label, onclick, kind = '', id) => el('button', { type: 'button', class: `btn ${kind}`.trim(), id: id ?? '', onclick: once(onclick) }, label);
