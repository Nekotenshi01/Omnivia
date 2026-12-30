// Barre de lecture, visible sur tous les écrans tant qu’une piste est chargée.
import { el, icon } from './dom.js';
import { clock, control } from './player.js';
import { t } from '../i18n.js';

const REPEATS = ['off', 'all', 'one'];
const POLL_MS = 500;

/** Image de la pochette, ou note de musique s’il n’y en a pas. */
export function cover(context, track, size = 256, className = 'cover-mini') {
  const frame = el('span', { class: className }, icon('music'));
  if (track) {
    const image = el('img', { alt: '', src: context.thumb(track.id, size, track.modified) });
    image.addEventListener('load', () => frame.replaceChildren(image), { once: true });
    image.addEventListener('error', () => image.remove(), { once: true });
    frame.append(image);
  }
  return frame;
}

export function createDock(host, context, onQueue) {
  let state = null;
  let shape = '';
  let dragging = false;
  let progress = null;
  let time = null;
  let total = null;
  let listeners = [];

  const command = async (action, value) => {
    const next = await context().actions.call('player_command', { action, value });
    if (next) apply(next);
  };

  function build() {
    const { track } = state;
    const playing = state.state === 'playing';
    const repeat = REPEATS.indexOf(state.repeat);
    progress = el('input', { type: 'range', class: 'seek', id: 'seek', min: '0', max: '1000', 'aria-label': t('viewer.progress') });
    progress.addEventListener('input', () => { dragging = true; });
    progress.addEventListener('change', () => {
      dragging = false;
      command('seek', Math.round((Number(progress.value) / 1000) * state.duration_ms));
    });
    time = el('span', { class: 'meta', id: 'dock-time' });
    total = el('span', { class: 'meta' });
    const volume = el('input', { type: 'range', class: 'volume', id: 'volume', min: '0', max: '1', step: '0.05', value: String(state.volume), 'aria-label': t('viewer.volume') });
    volume.addEventListener('change', () => command('volume', Number(volume.value)));
    const shuffle = control('shuffle', 'shuffle', t('slideshow.random'), () => command('shuffle', state.shuffle ? 0 : 1));
    shuffle.classList.toggle('primary', state.shuffle);
    shuffle.setAttribute('aria-pressed', String(state.shuffle));
    const again = control('repeat', 'repeat', t(`player.repeat.${state.repeat}`), () => command('repeat', (repeat + 1) % 3));
    again.classList.toggle('primary', repeat > 0);
    again.dataset.mode = state.repeat;
    if (state.repeat === 'one') again.append(el('small', {}, '1'));
    host.replaceChildren(el('div', { class: 'card dock' },
      el('div', { class: 'player-row' },
        cover(context(), track),
        el('span', { class: 'who' },
          el('b', { id: 'dock-title' }, track.title),
          el('small', { class: 'meta', id: 'dock-artist' }, [track.artist, track.album].filter(Boolean).join(' · '))),
        shuffle,
        control('player-previous', 'prev', t('viewer.previous'), () => command('previous')),
        control('player-toggle', playing ? 'pause' : 'play', t(playing ? 'viewer.pause' : 'viewer.play'), () => command('toggle')),
        control('player-stop', 'stop', t('viewer.stop'), () => command('stop')),
        control('player-next', 'next', t('viewer.next'), () => command('next')),
        again,
        el('span', { class: 'grow' }),
        icon('volume'),
        volume,
        control('player-queue', 'list', t('player.queue'), onQueue)),
      el('div', { class: 'player-row' }, time, progress, total)));
    host.firstChild.dataset.state = state.state;
  }

  function apply(next) {
    const before = state;
    state = next;
    if (!state.track) {
      if (shape) host.replaceChildren();
      shape = '';
    } else {
      const signature = JSON.stringify([state.state, state.track.id, state.track.title, state.shuffle, state.repeat, state.volume, document.documentElement.lang]);
      if (signature !== shape) {
        shape = signature;
        build();
      }
      time.textContent = clock(state.position_ms / 1000);
      total.textContent = clock(state.duration_ms / 1000);
      if (!dragging) progress.value = state.duration_ms ? String(Math.round((state.position_ms / state.duration_ms) * 1000)) : '0';
    }
    if (before && state.unreadable && state.unreadable !== before.unreadable) {
      context().actions.warn(t('player.unreadable', { name: state.unreadable }));
    }
    listeners.forEach((listener) => listener(state));
  }

  async function poll() {
    try {
      apply(await context().invoke('get_player'));
    } catch (code) {
      // La prochaine interrogation réessaie.
    }
    setTimeout(poll, POLL_MS);
  }
  poll();

  return {
    apply,
    command,
    get state() { return state; },
    /** Prévient la vue ouverte ; renvoie de quoi se désabonner. */
    watch(listener) {
      listeners.push(listener);
      return () => { listeners = listeners.filter((other) => other !== listener); };
    },
  };
}
