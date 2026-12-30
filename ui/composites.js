/* composites.js — comportement de la modale (adaptation provisoire, voir composites.css).
   Marqueurs : .modal-scrim[hidden] > .modal[role=dialog|alertdialog][aria-modal][aria-labelledby],
   [data-open="id-de-la-modale"], [data-close]. Échap ferme, Tab reste dans la modale,
   le focus revient au déclencheur. */
(() => {
  const $$ = (s, r = document) => [...r.querySelectorAll(s)];
  let last;
  const openModal = id => { const m = document.getElementById(id); if (!m) return; last = document.activeElement; m.hidden = false; const f = $$('input,select,button', m.querySelector('.modal'))[0]; if (f) f.focus(); };
  const closeModal = m => { m.hidden = true; if (last) last.focus(); };
  const openOne = () => $$('.modal-scrim').find(x => !x.hidden);
  function init() {
    $$('[data-open]').forEach(b => b.onclick = () => openModal(b.dataset.open));
    $$('[data-close]').forEach(b => b.onclick = () => closeModal(b.closest('.modal-scrim')));
    $$('.modal-scrim').forEach(s => s.addEventListener('mousedown', e => { if (e.target === s) closeModal(s); }));
    document.addEventListener('keydown', e => {
      const m = openOne(); if (!m) return;
      if (e.key === 'Escape') closeModal(m);
      if (e.key === 'Tab') {
        const f = $$('button:not(:disabled),input,select', m), a = f[0], z = f[f.length - 1];
        if (e.shiftKey && document.activeElement === a) { e.preventDefault(); z.focus(); }
        else if (!e.shiftKey && document.activeElement === z) { e.preventDefault(); a.focus(); }
      }
    });
  }
  window.DSModal = { open: openModal, close: closeModal };
  document.readyState === 'loading' ? document.addEventListener('DOMContentLoaded', init) : init();
})();
