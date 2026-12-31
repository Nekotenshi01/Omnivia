// Spectre du son écouté : les niveaux viennent du fichier (calculés par Omnivia) et
// suivent la position de lecture. Sans niveaux connus, rien n’est montré.
import { el } from './dom.js';

// Mêmes valeurs que crates/player/src/spectrum.rs.
const BANDS = 16;
const RATE = 25;
const CHUNK_MS = 30000;
const KEPT = 8;
const FRAME_MS = 33;

// 'music' ou 'video' → { id, position(), playing() }
const sources = new Map();
const chunks = new Map();
const heights = new Map();
let invoke = null;
let running = false;
let last = 0;

export const connect = (call) => { invoke = call; };

export const spectrum = (source, className = '') => el('span', { class: `spectrum ${className}`.trim(), 'data-source': source, 'aria-hidden': 'true' },
  ...Array.from({ length: BANDS }, () => el('i')));

/** Associe un son à ses barres ; `null` pour l’oublier. */
export function follow(name, source) {
  if (source) sources.set(name, source); else sources.delete(name);
  if (!running) { running = true; requestAnimationFrame(frame); }
}

/** Extrait de trente secondes : absent tant qu’il se calcule, faux s’il est impossible. */
function chunk(id, number) {
  const key = `${id}:${number}`;
  if (!chunks.has(key)) {
    chunks.set(key, null);
    invoke('get_levels', { id, from: number * CHUNK_MS })
      .then((bytes) => chunks.set(key, new Uint8Array(bytes)))
      .catch(() => chunks.set(key, false));
    if (chunks.size > KEPT) chunks.delete(chunks.keys().next().value);
  }
  return chunks.get(key);
}

function levels({ id, position }) {
  const at = position();
  const number = Math.floor(at / CHUNK_MS);
  const data = chunk(id, number);
  // Le suivant se prépare avant d’en avoir besoin.
  if (data && at % CHUNK_MS > CHUNK_MS * 0.6 && data.length === BANDS * RATE * (CHUNK_MS / 1000)) chunk(id, number + 1);
  if (!data) return data;
  const start = Math.floor(((at % CHUNK_MS) / 1000) * RATE) * BANDS;
  return data.subarray(start, start + BANDS);
}

function frame(now) {
  if (now - last < FRAME_MS) { requestAnimationFrame(frame); return; }
  last = now;
  let alive = false;
  // Animations coupées : pas de spectre (app.css), donc rien à calculer.
  if (document.documentElement.dataset.motion === 'reduced') { running = false; return; }
  for (const [name, source] of sources) {
    const nodes = document.querySelectorAll(`.spectrum[data-source=${name}]`);
    const playing = source.playing();
    const heard = playing && nodes.length ? levels(source) : null;
    const shown = heights.get(name) ?? new Float32Array(BANDS);
    let moving = false;
    for (let i = 0; i < BANDS; i += 1) {
      const target = heard ? (heard[i] ?? 0) / 255 : 0;
      // Monte vite, redescend en douceur.
      shown[i] += (target - shown[i]) * (target > shown[i] ? 0.6 : 0.2);
      moving ||= shown[i] > 0.01;
    }
    heights.set(name, shown);
    nodes.forEach((node) => {
      node.classList.toggle('is-off', heard === false);
      [...node.children].forEach((bar, i) => { bar.style.transform = `scaleY(${Math.max(0.08, shown[i]).toFixed(3)})`; });
    });
    alive ||= playing || moving;
  }
  running = alive;
  if (alive) requestAnimationFrame(frame);
}
