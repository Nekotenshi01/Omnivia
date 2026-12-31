// Lecture en cours : rôle de repos de la Capsule, présent sur tous les écrans.
import { command as button } from './capsule.js';
import { el, icon } from './dom.js';
import { heedPlayer } from './excerpt.js';
import { clock, control } from './player.js';
import { fill, showVolume, slider, volumeControl } from './range.js';
import { ORDERS, ORDER_ICONS, REPEATS, REPEAT_ICONS } from './route.js';
import { follow as listen, spectrum } from './spectrum.js';
import { t } from '../i18n.js';

const POLL_MS = 500;
// Durée d’un tour de disque.
const TURN_MS = 6000;
// Une pochette absente n’est pas redemandée à chaque mise à jour.
const missing = new Set();

/** Disque portant la pochette, ou une note de musique s’il n’y en a pas. `position` : son
    angle suit la lecture, et ne saute pas quand l’écran se redessine. */
export function cover(context, track, size = 256, className = 'cover-mini', position = 0) {
  const frame = picture(track && context.thumb(track.id, size, track.modified), `disc ${className}`);
  frame.style.animationDelay = `-${Math.round(position % TURN_MS)}ms`;
  return frame;
}

/** Pochette choisie pour une playlist, sinon celle de sa première piste. */
export const playlistCover = (context, list, first, size, className) => picture(
  list.cover ? context.thumb(`p${list.id}`, size, list.cover) : first && context.thumb(first.id, size, first.modified), className);

function picture(src, className) {
  const frame = el('span', { class: className }, icon('music'));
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
  // Moment où la position a été lue : elle avance entre deux interrogations.
  let stamp = 0;
  const position = () => (state ? state.position_ms + (state.state === 'playing' ? performance.now() - stamp : 0) : 0);

  const command = async (action, value) => {
    sent += 1;
    const next = await context().actions.call('player_command', { action, value });
    sent += 1;
    if (next) apply(next);
  };
  /** Autre commande du lecteur, dont la réponse est aussi son état. */
  const send = async (name, args) => {
    sent += 1;
    const next = await context().actions.call(name, args);
    sent += 1;
    if (next) apply(next);
    return next;
  };
  // Le son suit la barre pendant le geste, une demande à la fois.
  let wanted = null;
  let adjusting = false;
  let held = false;
  async function setVolume(value) {
    wanted = value;
    if (adjusting) return;
    adjusting = true;
    while (wanted !== null) {
      const next = wanted;
      wanted = null;
      await command('volume', next);
    }
    adjusting = false;
  }
  async function nextOrder() {
    const next = (ORDERS.indexOf(state.shuffle) + 1) % ORDERS.length;
    await command('shuffle', next);
    if (ORDERS[next] !== 'favorites') return;
    const found = await context().invoke('get_favorites', { media: 'audio', pages: 1 }).catch(() => null);
    if (found && !found.total) context().actions.warn(t('order.noFavorite'));
  }
  const nextRepeat = () => command('repeat', (REPEATS.indexOf(state.repeat) + 1) % REPEATS.length);
  let starting = false;
  const playAll = async () => {
    if (starting) return;
    starting = true;
    sent += 1;
    // Une file d’attente préparée passe avant toute la musique.
    const next = state?.waiting
      ? await context().actions.call('player_command', { action: 'play', value: null })
      : await context().actions.call('play_songs', { ids: null, start: null, shuffle: null });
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
          button('player-toggle', 'play', t(state?.waiting ? 'viewer.play' : 'music.playAll'), { round: true, disabled: !songs && !state?.waiting }),
          button('player-next', 'next', t('viewer.next'), { disabled: true, optional: true }),
        ],
        tools: [queue],
      }, { 'player-toggle': playAll, 'player-queue': onQueue });
      return;
    }
    capsule.show('playback', {
      context: [
        cover(context(), track, 256, 'cover-mini', position()),
        el('div', {},
          el('span', { class: 'capsule-title', id: 'dock-title' }, track.title),
          el('span', { class: 'meta', id: 'dock-artist' }, [track.artist, track.album].filter(Boolean).join(' · '))),
        spectrum('music', 'optional'),
      ],
      main: [
        button('player-previous', 'prev', t('viewer.previous'), { optional: true }),
        button('player-toggle', playing ? 'pause' : 'play', t(playing ? 'viewer.pause' : 'viewer.play'), { round: true }),
        button('player-next', 'next', t('viewer.next')),
      ],
      tools: [
        el('span', { class: 'meta optional', id: 'dock-time' }, clock(state.position_ms / 1000)),
        slider({ class: 'seek optional', id: 'seek', min: '0', max: '1000', 'aria-label': t('viewer.progress') }),
        volumeControl(state.volume),
        button('shuffle', ORDER_ICONS[state.shuffle], t(`order.${state.shuffle}`), { pressed: state.shuffle !== 'off', optional: true }),
        button('loop', REPEAT_ICONS[state.repeat], t(`player.repeat.${state.repeat}`), { pressed: state.repeat !== 'off', optional: true }),
        queue,
      ],
    }, {
      'player-previous': () => command('previous'),
      'player-toggle': () => command('toggle'),
      'player-next': () => command('next'),
      'player-queue': onQueue,
      shuffle: nextOrder,
      loop: nextRepeat,
      'volume:input': ({ target }) => { held = true; target.setAttribute('aria-valuetext', `${Math.round(Number(target.value) * 100)} %`); setVolume(Number(target.value)); },
      'volume:change': () => { held = false; },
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
    fill(range);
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
    const signature = JSON.stringify([state?.state, track?.id, track?.title, track?.modified, state?.shuffle, state?.repeat, !!state?.waiting, context().artwork?.(track?.id), document.documentElement.lang, track ? 0 : context().index?.summary.audios]);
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
    if (!held && !adjusting) showVolume(state.volume);
  }

  function apply(next) {
    const before = state;
    state = next;
    stamp = performance.now();
    heedPlayer(state.state);
    // Les disques des listes tournent avec la musique.
    document.body.dataset.player = state.state;
    listen('music', state.track ? { id: state.track.id, position, playing: () => state.state === 'playing' } : null);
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

  /** Commandes rares, sur l’écran « Lecture en cours » : arrêt et répétition. */
  function modes(onLeave) {
    const stop = control('player-stop', 'stop', t('viewer.stop'), () => command('stop'));
    const again = control('repeat', 'repeat', '', nextRepeat);
    const label = el('span', { class: 'meta', id: 'repeat-label' });
    // En fenêtre étroite, la Capsule n’a pas la place de ces trois commandes.
    const previous = control('now-previous', 'prev', t('viewer.previous'), () => command('previous'));
    const mix = control('now-shuffle', 'shuffle', '', nextOrder);
    const elapsed = el('span', { class: 'meta' });
    const seek = slider({ id: 'now-seek', min: '0', max: '1000', 'aria-label': t('viewer.progress') });
    [previous, mix].forEach((node) => node.classList.add('narrow-only'));
    let seeking = false;
    seek.addEventListener('input', () => { seeking = true; });
    seek.addEventListener('change', () => { seeking = false; seekTo(seek); });
    const name = (node, text, on) => {
      node.dataset.tip = text;
      node.setAttribute('aria-label', text);
      node.setAttribute('aria-pressed', String(on));
    };
    const update = (now) => {
      const text = t(`player.repeat.${now.repeat}`);
      again.dataset.mode = now.repeat;
      again.querySelector('use').setAttribute('href', `#i-${REPEAT_ICONS[now.repeat]}`);
      name(again, text, now.repeat !== 'off');
      name(mix, t(`order.${now.shuffle}`), now.shuffle !== 'off');
      mix.querySelector('use').setAttribute('href', `#i-${ORDER_ICONS[now.shuffle]}`);
      label.textContent = [text, t(`order.${now.shuffle}`)].join(' · ');
      stop.disabled = now.state === 'stopped';
      if (!seeking) follow(seek);
      elapsed.textContent = clock(now.position_ms / 1000);
    };
    update(state);
    onLeave(api.watch(update));
    return el('div', { class: 'actions' },
      el('span', { class: 'volume-row narrow-only' }, elapsed, seek),
      el('div', { class: 'toolbar', role: 'toolbar', 'aria-label': t('player.controls') }, previous, stop, again, mix),
      label);
  }

  const api = {
    apply,
    command,
    send,
    position,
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
