/* composites.js : comportement de la modale.
   Marqueurs : .modal-scrim[hidden] > .card.modal[role=dialog|alertdialog][aria-modal][aria-labelledby],
   [data-open="id-de-la-modale"], [data-close]. Échap ferme, Tab reste dans la modale, le focus revient au déclencheur. */
(() => {
  const FOCUSABLE = 'button:not(:disabled),input:not(:disabled),select:not(:disabled),textarea:not(:disabled),a[href]';
  let last;
  const current = () => document.querySelector('.modal-scrim:not([hidden])');
  const open = id => { const m = document.getElementById(id); if (!m) return; last = document.activeElement; m.hidden = false; const f = m.querySelector('[autofocus],input,select,textarea') || m.querySelector(FOCUSABLE); if (f) f.focus(); };
  const close = m => { m.hidden = true; if (last && last.isConnected) last.focus(); };
  document.addEventListener('click', e => { const t = e.target.closest && e.target.closest('[data-open],[data-close]'); if (!t) return; if (t.dataset.open) open(t.dataset.open); else close(t.closest('.modal-scrim')); });
  document.addEventListener('mousedown', e => { if (e.target.matches && e.target.matches('.modal-scrim')) close(e.target); });
  document.addEventListener('keydown', e => {
    const m = current(); if (!m) return;
    if (e.key === 'Escape') close(m);
    if (e.key === 'Tab') { const f = [...m.querySelectorAll(FOCUSABLE)], a = f[0], z = f[f.length - 1]; if (e.shiftKey && document.activeElement === a) { e.preventDefault(); z.focus(); } else if (!e.shiftKey && document.activeElement === z) { e.preventDefault(); a.focus(); } }
  });
  window.DSModal = { open, close };
})();
