// Lecture en cours : rôle de repos de la Capsule, présent sur tous les écrans.
import { command as button } from './capsule.js';
import { el, icon } from './dom.js';
import { clock, control } from './player.js';
import { t } from '../i18n.js';

const REPEATS = ['off', 'all', 'one'];
const POLL_MS = 500;
// Une pochette absente n’est pas redemandée à chaque mise à jour.
const missing = new Set();

/** Image de la pochette, ou note de musique s’il n’y en a pas. */
export function cover(context, track, size = 256, className = 'cover-mini') {
  const frame = el('span', { class: className }, icon('music'));
  const src = track && context.thumb(track.id, size, track.modified);
  if (src && !missing.has(src)) {
    const image = el('img', { alt: '', src });
    image.addEventListener('error', () => { missing.add(src); image.remove(); }, { once: true });
    frame.append(image);
  }
  return frame;
}

/** `isFree` : faux quand un écran occupe la Capsule. */
export function createDock(capsule, context, { isFree, onQueue }) {
  let state = null;
  let shape = '';
  let dragging = false;
  let listeners = [];
  // Une réponse demandée avant le dernier geste est périmée.
  let sent = 0;
  let revision = null;

  const command = async (action, value) => {
    sent += 1;
    const next = await context().actions.call('player_command', { action, value });
    sent += 1;
    if (next) apply(next);
  };
  let starting = false;
  const playAll = async () => {
    if (starting) return;
    starting = true;
    sent += 1;
    const next = await context().actions.call('play_songs', { ids: null, start: 0, shuffle: null });
    starting = false;
    sent += 1;
    if (next) apply(next);
  };

  capsule.host.addEventListener('error', ({ target }) => {
    if (target.nodeName !== 'IMG') return;
    missing.add(target.src);
    target.remove();
  }, true);

  function show() {
    const track = state?.track;
    const songs = context().index?.summary.audios ?? 0;
    const playing = state?.state === 'playing';
    const queue = button('player-queue', 'list', t('player.queue'));
    if (!track) {
      capsule.show('idle', {
        context: [
          cover(context(), null),
          el('div', {}, el('span', { class: 'capsule-title' }, t('player.idle')), el('span', { class: 'meta' }, t(songs ? 'player.idleHelp' : 'player.idleEmpty'))),
        ],
        main: [
          button('player-previous', 'prev', t('viewer.previous'), { disabled: true, optional: true }),
          button('player-toggle', 'play', t('music.playAll'), { round: true, disabled: !songs }),
          button('player-next', 'next', t('viewer.next'), { disabled: true, optional: true }),
        ],
        tools: [queue],
      }, { 'player-toggle': playAll, 'player-queue': onQueue });
      return;
    }
    capsule.show('playback', {
      context: [
        cover(context(), track),
        el('div', {},
          el('span', { class: 'capsule-title', id: 'dock-title' }, track.title),
          el('span', { class: 'meta', id: 'dock-artist' }, [track.artist, track.album].filter(Boolean).join(' · '))),
      ],
      main: [
        button('player-previous', 'prev', t('viewer.previous'), { optional: true }),
        button('player-toggle', playing ? 'pause' : 'play', t(playing ? 'viewer.pause' : 'viewer.play'), { round: true }),
        button('player-next', 'next', t('viewer.next')),
      ],
      tools: [
        el('span', { class: 'meta optional', id: 'dock-time' }, clock(state.position_ms / 1000)),
        el('input', { type: 'range', class: 'seek optional', id: 'seek', min: '0', max: '1000', 'aria-label': t('viewer.progress') }),
        button('shuffle', 'shuffle', t('slideshow.random'), { pressed: state.shuffle, optional: true }),
        queue,
      ],
    }, {
      'player-previous': () => command('previous'),
      'player-toggle': () => command('toggle'),
      'player-next': () => command('next'),
      'player-queue': onQueue,
      shuffle: () => command('shuffle', state.shuffle ? 0 : 1),
      'seek:input': () => { dragging = true; },
      'seek:change': ({ target }) => {
        dragging = false;
        seekTo(target);
      },
    });
  }

  /** Pose l’avancement du morceau sur un curseur. */
  function follow(range) {
    range.value = state.duration_ms ? String(Math.round((state.position_ms / state.duration_ms) * 1000)) : '0';
    range.setAttribute('aria-valuetext', t('viewer.elapsed', { time: clock(state.position_ms / 1000), total: clock(state.duration_ms / 1000) }));
  }
  const seekTo = (range) => command('seek', Math.round((Number(range.value) / 1000) * state.duration_ms));

  /** Redessine seulement si quelque chose a changé ; l’avancement est posé sur place. */
  function draw(force = false) {
    // Une pochette ajoutée depuis se redemande après une analyse.
    const analyzed = context().index?.status.revision;
    if (analyzed !== revision) { revision = analyzed; missing.clear(); }
    if (!isFree()) { shape = ''; return; }
    const track = state?.track;
    const signature = JSON.stringify([state?.state, track?.id, track?.title, track?.modified, state?.shuffle, document.documentElement.lang, track ? 0 : context().index?.summary.audios]);
    if (force || signature !== shape) {
      shape = signature;
      show();
    }
    capsule.host.dataset.state = track ? state.state : 'idle';
    if (!track) return;
    const time = document.getElementById('dock-time');
    const progress = document.getElementById('seek');
    time.textContent = clock(state.position_ms / 1000);
    if (!dragging) follow(progress);
  }

  function apply(next) {
    const before = state;
    state = next;
    draw();
    if (before && state.unreadable && state.unreadable !== before.unreadable) {
      context().actions.warn(t('player.unreadable', { name: state.unreadable }));
    }
    listeners.forEach((listener) => listener(state));
  }

  async function poll() {
    const at = sent;
    try {
      const next = await context().invoke('get_player');
      if (at === sent) apply(next);
    } catch (code) {
      // La prochaine interrogation réessaie.
    }
    setTimeout(poll, POLL_MS);
  }

  /** Commandes rares, sur l’écran « Lecture en cours » : arrêt, répétition, volume. */
  function modes(onLeave) {
    const stop = control('player-stop', 'stop', t('viewer.stop'), () => command('stop'));
    const again = control('repeat', 'repeat', '', () => command('repeat', (REPEATS.indexOf(state.repeat) + 1) % 3));
    const label = el('span', { class: 'meta', id: 'repeat-label' });
    const volume = el('input', { type: 'range', class: 'volume', id: 'volume', min: '0', max: '1', step: '0.05', 'aria-label': t('viewer.volume') });
    // En fenêtre étroite, la Capsule n’a pas la place de ces trois commandes.
    const previous = control('now-previous', 'prev', t('viewer.previous'), () => command('previous'));
    const mix = control('now-shuffle', 'shuffle', t('slideshow.random'), () => command('shuffle', state.shuffle ? 0 : 1));
    const elapsed = el('span', { class: 'meta' });
    const seek = el('input', { type: 'range', id: 'now-seek', min: '0', max: '1000', 'aria-label': t('viewer.progress') });
    [previous, mix].forEach((node) => node.classList.add('narrow-only'));
    let seeking = false;
    seek.addEventListener('input', () => { seeking = true; });
    seek.addEventListener('change', () => { seeking = false; seekTo(seek); });
    let held = false;
    volume.addEventListener('input', () => { held = true; });
    volume.addEventListener('change', () => { held = false; command('volume', Number(volume.value)); });
    const update = (now) => {
      const text = t(`player.repeat.${now.repeat}`);
      again.dataset.mode = now.repeat;
      again.dataset.tip = text;
      again.setAttribute('aria-label', text);
      again.setAttribute('aria-pressed', String(now.repeat !== 'off'));
      label.textContent = text;
      stop.disabled = now.state === 'stopped';
      mix.setAttribute('aria-pressed', String(!!now.shuffle));
      if (!seeking) follow(seek);
      elapsed.textContent = clock(now.position_ms / 1000);
      if (!held) volume.value = String(now.volume);
      volume.setAttribute('aria-valuetext', `${Math.round(Number(volume.value) * 100)} %`);
    };
    update(state);
    onLeave(api.watch(update));
    return el('div', { class: 'actions' },
      el('span', { class: 'volume-row narrow-only' }, elapsed, seek),
      el('div', { class: 'toolbar', role: 'toolbar', 'aria-label': t('player.controls') }, previous, stop, again, mix),
      label,
      el('span', { class: 'volume-row' }, icon('volume'), volume));
  }

  const api = {
    apply,
    command,
    draw,
    modes,
    get state() { return state; },
    /** Prévient la vue ouverte ; renvoie de quoi se désabonner. */
    watch(listener) {
      listeners.push(listener);
      return () => { listeners = listeners.filter((other) => other !== listener); };
    },
  };
  draw();
  poll();
  return api;
}
