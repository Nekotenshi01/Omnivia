// Fond d’une carte de l’accueil : des images de la galerie, tirées au hasard.
import { el } from './dom.js';
import { framed, makeFrame } from './frames.js';

const SHOWN = 28;
const kept = {};

export function mosaic(context, media) {
  const box = el('span', { class: 'mosaic', 'data-mosaic': media, 'aria-hidden': 'true' });
  let revision;

  // Peu d’images : moins de rangées, plutôt que des cases vides.
  const fit = () => {
    const count = box.childElementCount;
    box.style.setProperty('--rows', count >= 9 ? 3 : count >= 4 ? 2 : 1);
  };
  function cell([id, version], spare) {
    const image = el('img', { alt: '', decoding: 'async', src: context.thumb(id, 256, version) });
    const drop = () => { image.remove(); if (spare.length) box.append(cell(spare.shift(), spare)); fit(); };
    image.addEventListener('load', () => image.classList.add('is-ready'), { once: true });
    image.addEventListener('error', async () => {
      if (media !== 'video' || !await makeFrame(context, id, version)) { drop(); return; }
      image.addEventListener('error', drop, { once: true });
      image.src = context.thumb(id, 256, framed(version));
    }, { once: true });
    return image;
  }
  function draw() {
    const list = kept[media].list;
    const spare = list.slice(SHOWN);
    box.replaceChildren(...list.slice(0, SHOWN).map((one) => cell(one, spare)));
    fit();
  }
  /** Relit la sélection si la bibliothèque a changé ; pleine, elle ne bouge plus sous les yeux. */
  async function update(index) {
    const next = index?.status.revision;
    if (next === undefined || next === revision) return;
    const first = revision === undefined;
    revision = next;
    if (first ? kept[media]?.revision === next : kept[media]?.list.length >= SHOWN) return;
    const list = await context.invoke('get_mosaic', { media }).catch(() => null);
    if (!list) return;
    kept[media] = { revision: next, list };
    if (box.isConnected) draw();
  }
  if (kept[media]) draw();
  return { box, update };
}
