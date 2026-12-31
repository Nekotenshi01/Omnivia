// Spectre du son écouté : les niveaux viennent du fichier (calculés par Omnivia) et
// suivent la position de lecture. Sans niveaux connus, rien n’est montré.
import { el } from './dom.js';

// Mêmes valeurs que crates/player/src/spectrum.rs.
const BANDS = 16;
const RATE = 25;
const CHUNK_MS = 30000;
const KEPT = 8;
const FRAME_MS = 33;
// Un curseur qu’on glisse traverse la vidéo : seul l’endroit où il se pose est calculé.
const SETTLE_MS = 200;
const RETRY_MS = 4000;

// 'music' ou 'video' → { id, position(), playing() }
const sources = new Map();
const chunks = new Map();
const heights = new Map();
let invoke = null;
let running = false;
let last = 0;
// Un seul calcul à la fois, pour l’extrait voulu en dernier.
let busy = false;
let wanted = { key: null, since: 0 };
let rest = 0;

export const connect = (call) => { invoke = call; };

export const spectrum = (source, className = '') => el('span', { class: `spectrum ${className}`.trim(), 'data-source': source, 'aria-hidden': 'true' },
  ...Array.from({ length: BANDS }, () => el('i')));

/** Associe un son à ses barres ; `null` pour l’oublier. */
export function follow(name, source) {
  if (source) sources.set(name, source); else sources.delete(name);
  if (!running) { running = true; requestAnimationFrame(frame); }
}

/** Extrait de trente secondes : absent tant qu’il se calcule, faux s’il est impossible. */
function chunk(id, number, ahead = false) {
  const key = `${id}:${number}`;
  if (chunks.has(key)) return chunks.get(key);
  const now = performance.now();
  if (!ahead && wanted.key !== key) wanted = { key, since: now };
  if (busy || now < rest || (!ahead && now - wanted.since < SETTLE_MS)) return null;
  busy = true;
  invoke('get_levels', { id, from: number * CHUNK_MS })
    .then((bytes) => chunks.set(key, new Uint8Array(bytes)))
    // Un format impossible le reste ; une panne passagère mérite un autre essai.
    .catch((code) => { if (code === 'unsupported') chunks.set(key, false); else rest = performance.now() + RETRY_MS; })
    .finally(() => {
      busy = false;
      if (chunks.size > KEPT) chunks.delete(chunks.keys().next().value);
    });
  return null;
}

function levels({ id, position }) {
  const at = position();
  const number = Math.floor(at / CHUNK_MS);
  const data = chunk(id, number);
  // Le suivant se prépare avant d’en avoir besoin.
  if (data && at % CHUNK_MS > CHUNK_MS * 0.6 && data.length === BANDS * RATE * (CHUNK_MS / 1000)) chunk(id, number + 1, true);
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
