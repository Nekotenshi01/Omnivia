// Extrait d’une musique : vingt secondes, sans toucher à la liste. La lecture en cours
// se met en pause, puis reprend.
import { t } from '../i18n.js';

const LENGTH_S = 20;
// Le début d’un morceau dit rarement ce qu’il est : on part du premier tiers.
const FROM = 1 / 3;
let current = null;
const watchers = new Set();

export const excerptOf = () => current?.id ?? null;
export const watchExcerpt = (listener) => { watchers.add(listener); return () => watchers.delete(listener); };

/** La musique relancée d’ailleurs fait taire l’extrait ; arrêtée, elle ne repart pas après lui. */
export function heedPlayer(state) {
  if (!current?.audio) return;
  if (state === 'playing') stopExcerpt(false);
  if (state === 'stopped' && current) current.paused = false;
}

/** Rend la promesse de la reprise. */
export function stopExcerpt(resume = true) {
  if (!current) return Promise.resolve();
  const { audio, timer, paused, pausing, player } = current;
  clearTimeout(timer);
  current = null;
  if (audio) {
    audio.pause();
    audio.removeAttribute('src');
    audio.load();
  }
  // La reprise ne doit pas doubler la pause encore en route.
  const back = paused && resume ? pausing.then(() => player.command('play')) : Promise.resolve();
  watchers.forEach((listener) => listener());
  return back;
}

export async function toggleExcerpt(context, song) {
  const same = excerptOf() === song.id;
  // D’un extrait à l’autre, la musique reste en pause.
  const before = current;
  stopExcerpt(same);
  if (same) return;
  const { player } = context;
  const playing = !before?.paused && player.state?.state === 'playing';
  const mine = {
    id: song.id, audio: null, timer: null, player,
    paused: playing || !!before?.paused,
    pausing: playing ? player.command('pause') : before?.pausing ?? Promise.resolve(),
  };
  current = mine;
  watchers.forEach((listener) => listener());
  await mine.pausing;
  if (current !== mine) return;
  const audio = new Audio(context.source(song.id, song.modified));
  mine.audio = audio;
  audio.volume = player.state?.volume ?? 1;
  audio.addEventListener('loadedmetadata', () => { if (audio.duration > LENGTH_S * 1.5) audio.currentTime = audio.duration * FROM; }, { once: true });
  audio.addEventListener('ended', () => { if (current === mine) stopExcerpt(); });
  audio.addEventListener('error', () => {
    if (current !== mine) return;
    // La reprise efface le bandeau : le message vient après.
    stopExcerpt().then(() => context.actions.warn(t('music.excerptFailed', { name: song.title })));
  });
  audio.play().catch(() => {});
  mine.timer = setTimeout(() => { if (current === mine) stopExcerpt(); }, LENGTH_S * 1000);
}
