// Visionneuse d’images et lecteur vidéo, sur la liste d’où l’on vient.
import { command } from '../components/capsule.js';
import { el, icon } from '../components/dom.js';
import { fileActions, mediaMenu } from '../components/actions.js';
import { factList } from '../components/facts.js';
import { favoriteButton } from '../components/favorite.js';
import { showVolume, fill, slider, volumeControl } from '../components/range.js';
import { follow, spectrum } from '../components/spectrum.js';
import { createRoute } from '../components/route.js';
import { backButton, clock, control, isFullscreen, keepFullscreen, setFullscreen } from '../components/player.js';
import { t } from '../i18n.js';

const SAVE_EVERY_MS = 5000;
const PAN = 80;
let volume = 1;
// En fenêtre étroite, l’image garde la place ; le bouton ouvre les informations.
let showInfo = innerWidth > 720;

/** Image ajustée à la scène, puis zoom, déplacement et rotation d’affichage. */
function imageStage(context, item) {
  const view = { zoom: 1, turn: 0, x: 0, y: 0 };
  const image = el('img', { alt: item.name, src: context.source(item.id, item.modified), draggable: false });
  const stage = el('div', { class: 'stage', id: 'stage' }, image);
  const level = el('span', { class: 'meta', id: 'zoom-level' }, t('viewer.fit'));
  const apply = () => {
    // Une image tournée d’un quart doit encore tenir dans la scène.
    const sideways = view.turn % 180 !== 0;
    // Agrandie, l’image ne sort jamais entièrement de la scène.
    if (view.zoom > 1) {
      const [w, h] = sideways ? [image.offsetHeight, image.offsetWidth] : [image.offsetWidth, image.offsetHeight];
      const hold = (value, side) => Math.min((side * view.zoom) / 2, Math.max((-side * view.zoom) / 2, value));
      view.x = hold(view.x, w);
      view.y = hold(view.y, h);
    }
    const fit = sideways && image.offsetWidth ? Math.min(1, stage.clientHeight / image.offsetWidth, stage.clientWidth / image.offsetHeight) : 1;
    image.style.transform = `translate(${view.x}px, ${view.y}px) scale(${view.zoom * fit}) rotate(${view.turn}deg)`;
    level.textContent = view.zoom === 1 ? t('viewer.fit') : `${Math.round(view.zoom * 100)} %`;
    stage.classList.toggle('is-zoomed', view.zoom > 1);
  };
  const zoom = (factor) => {
    view.zoom = Math.min(8, Math.max(0.25, Math.abs(view.zoom * factor - 1) < 0.01 ? 1 : view.zoom * factor));
    if (view.zoom <= 1) { view.x = 0; view.y = 0; }
    apply();
  };
  const rotate = () => { view.turn = (view.turn + 90) % 360; apply(); };
  stage.addEventListener('wheel', (event) => { event.preventDefault(); zoom(event.deltaY < 0 ? 1.25 : 0.8); }, { passive: false });
  stage.addEventListener('pointerdown', (event) => {
    if (view.zoom <= 1) return;
    stage.setPointerCapture(event.pointerId);
    const from = { x: event.clientX - view.x, y: event.clientY - view.y };
    const move = (e) => { view.x = e.clientX - from.x; view.y = e.clientY - from.y; apply(); };
    stage.addEventListener('pointermove', move);
    stage.addEventListener('pointerup', () => stage.removeEventListener('pointermove', move), { once: true });
  });
  image.addEventListener('error', () => stage.replaceChildren(el('div', { class: 'empty', id: 'unreadable' }, icon('image'), el('p', {}, t('viewer.imageUnreadable')))), { once: true });
  return {
    stage,
    tools: [
      control('zoom-out', 'minus', t('viewer.zoomOut'), () => zoom(0.8)),
      level,
      control('zoom-in', 'plus', t('viewer.zoomIn'), () => zoom(1.25)),
      control('rotate', 'rotate-right', t('viewer.rotate'), rotate),
    ],
    keys: { '+': () => zoom(1.25), '-': () => zoom(0.8), r: rotate },
    /** Maj et flèches déplacent une image agrandie ; les flèches seules changent d’image. */
    pan(key) {
      const step = { ArrowLeft: [PAN, 0], ArrowRight: [-PAN, 0], ArrowUp: [0, PAN], ArrowDown: [0, -PAN] }[key];
      if (!step || view.zoom <= 1) return false;
      view.x += step[0];
      view.y += step[1];
      apply();
      return true;
    },
  };
}

/** Lecteur : reprise à la dernière position, format illisible confié à Windows. */
function videoStage(context, item, { onChange, onEnd }) {
  const video = el('video', { src: context.source(item.id, item.modified), preload: 'metadata', id: 'video' });
  const stage = el('div', { class: 'stage', id: 'stage' }, video);
  // En fenêtre étroite, la Capsule n’a pas la place de l’avancement : il passe sous l’image.
  const [narrowProgress, narrowTime] = [slider({ min: '0', max: '1000', 'aria-label': t('viewer.progress') }), el('span', { class: 'meta' }, '0:00')];
  let saved = 0;
  let failed = false;
  let counted = false;
  const save = () => {
    if (failed || !video.duration) return;
    saved = Date.now();
    context.invoke('set_position', { id: item.id, position: Math.round(video.currentTime * 1000), duration: Math.round(video.duration * 1000) }).catch(() => {});
  };
  const elapsed = () => `${clock(video.currentTime)} / ${clock(video.duration)}`;
  const show = () => {
    // La Capsule recopie ses éléments : on les retrouve par leur nom.
    [narrowTime, document.getElementById('time')].forEach((time) => { if (time) time.textContent = elapsed(); });
    [narrowProgress, document.getElementById('progress')].forEach((progress) => {
      if (!progress) return;
      progress.value = video.duration ? String(Math.round((video.currentTime / video.duration) * 1000)) : '0';
      fill(progress);
      progress.setAttribute('aria-valuetext', t('viewer.elapsed', { time: clock(video.currentTime), total: clock(video.duration) }));
    });
    showVolume(volume);
  };
  // Une vue compte comme une écoute : après trente secondes, ou la moitié d’une vidéo courte.
  const count = () => {
    const due = video.duration > 0 && video.currentTime >= Math.min(video.duration / 2, 30);
    if (due && !counted && !video.paused && item.id > 0) context.invoke('mark_played', { id: item.id }).catch(() => {});
    counted = due;
  };
  const reach = ({ target }) => { if (video.duration) video.currentTime = (Number(target.value) / 1000) * video.duration; };
  const play = () => video.play()?.catch(() => {});
  const toggle = () => (video.paused ? play() : video.pause());
  const stop = () => { video.pause(); video.currentTime = 0; save(); };
  const jump = (seconds) => { video.currentTime = Math.min(video.duration || 0, Math.max(0, video.currentTime + seconds)); };
  video.volume = volume;
  video.addEventListener('loadedmetadata', async () => {
    show();
    try {
      const position = await context.invoke('get_position', { id: item.id });
      if (position) video.currentTime = position / 1000;
    } catch (code) {
      // Sans position connue, on part du début.
    }
  }, { once: true });
  video.addEventListener('timeupdate', () => { show(); count(); if (Date.now() - saved > SAVE_EVERY_MS) save(); });
  video.addEventListener('pause', () => { save(); onChange(); });
  video.addEventListener('play', () => {
    follow('video', { id: item.id, position: () => video.currentTime * 1000, playing: () => !failed && !video.paused });
    onChange();
  });
  video.addEventListener('ended', onEnd);
  video.addEventListener('click', toggle);
  video.addEventListener('error', () => {
    failed = true;
    onChange();
    stage.replaceChildren(el('div', { class: 'empty', id: 'unreadable' },
      icon('film'),
      el('p', {}, t('viewer.videoUnreadable')),
      el('button', { type: 'button', class: 'btn primary', id: 'open-external', onclick: () => context.actions.call('open_external', { id: item.id }) }, t('viewer.openExternal'))));
  }, { once: true });
  narrowProgress.addEventListener('input', reach);
  const skip = (id, seconds) => el('button', { type: 'button', class: 'btn ghost', id, 'aria-label': t(seconds > 0 ? 'viewer.forward' : 'viewer.backward', { seconds: Math.abs(seconds) }), onclick: () => jump(seconds) }, `${seconds > 0 ? '+' : '−'}${Math.abs(seconds)} s`);
  const bar = el('div', { class: 'video-bar narrow-only' }, narrowTime, narrowProgress);
  return {
    stage,
    tools: [skip('back-10', -10), control('stop', 'stop', t('viewer.stop'), stop), skip('forward-10', 10)],
    bar,
    show,
    capsule: () => [
      el('span', { class: 'meta optional', id: 'time' }, elapsed()),
      slider({ class: 'seek optional', id: 'progress', min: '0', max: '1000', 'aria-label': t('viewer.progress') }),
      volumeControl(volume),
    ],
    on: {
      'progress:input': reach,
      'volume:input': ({ target }) => { volume = Number(target.value); video.volume = volume; showVolume(volume); },
    },
    toggle,
    play,
    replay: () => { video.currentTime = 0; play(); },
    get playing() { return !failed && !video.paused; },
    get failed() { return failed; },
    keys: { ' ': toggle, j: () => jump(-10), l: () => jump(10) },
    // Une vidéo détachée de la page continuerait à jouer.
    leave: () => { follow('video', null); save(); video.pause(); video.removeAttribute('src'); video.load(); },
  };
}

async function fillInfo(context, item, { panel, albumButton, details, favorite }) {
  if (item.id < 0) {
    details.replaceChildren(el('p', { class: 'meta' }, t('viewer.outside')));
    return;
  }
  let info;
  try {
    info = await context.invoke('get_media', { id: item.id });
  } catch (code) {
    return;
  }
  const { detail } = info;
  favorite.state.set(info.favorite);
  const current = detail.locations.find((l) => l.id === item.id) ?? detail.locations[0];
  const folderPath = current.path.slice(0, Math.max(current.path.lastIndexOf('\\'), current.path.lastIndexOf('/')));
  const name = folderPath.split(/[\\/]/).pop() || folderPath;
  albumButton.lastChild.textContent = t('viewer.album', { name });
  albumButton.disabled = false;
  albumButton.dataset.tip = albumButton.lastChild.textContent;
  albumButton.setAttribute('aria-label', albumButton.lastChild.textContent);
  albumButton.onclick = () => context.openAlbum(detail.folder);
  details.replaceChildren(factList(info));
  panel.dataset.loaded = 'true';
}

export default {
  render: (context) => {
    const { list, index } = context.viewer;
    const item = list[index];
    const film = item.media === 'video';
    const go = (step) => (route ? route.go(step) : context.showItem((index + step + list.length) % list.length));
    const fullscreen = () => setFullscreen(context.invoke, frame, !isFullscreen()).then(showCapsule);
    const favorite = favoriteButton(context, item.id);
    const body = film ? videoStage(context, item, { onChange: () => showCapsule(), onEnd: () => route.ended() }) : imageStage(context, item);
    const route = film ? createRoute(context, body, () => showCapsule()) : null;
    if (route) body.bar.append(...route.narrow);
    const main = film ? body.toggle : context.playFrom;

    // Le geste principal : lire la vidéo, ou lancer le diaporama depuis cette image.
    function showCapsule() {
      context.capsule(film ? 'video' : 'viewer', {
        context: [
          el('div', { id: 'viewer-name', 'aria-live': 'polite' },
            el('span', { class: 'capsule-title' }, item.name),
            el('span', { class: 'meta' }, t('viewer.position', { index: index + 1, total: list.length }))),
          film && !body.failed && spectrum('video', 'optional'),
        ].filter(Boolean),
        main: [
          command('previous', 'left', t('viewer.previous')),
          command('play', film && body.playing ? 'pause' : 'play', t(film ? (body.playing ? 'viewer.pause' : 'viewer.play') : 'viewer.slideshow'), { round: true, disabled: film && body.failed }),
          command('next', 'right', t('viewer.next')),
        ],
        tools: [
          ...(film && !body.failed ? body.capsule() : []),
          ...(route?.buttons() ?? []),
          command('fullscreen', 'full', t('viewer.fullscreen'), { optional: true, pressed: isFullscreen() }),
        ],
      }, { previous: () => go(-1), play: main, next: () => go(1), fullscreen, ...body.on, ...route?.on });
      body.show?.();
      route?.show();
    }

    const albumButton = el('button', { type: 'button', class: 'btn ghost', id: 'open-album', disabled: true }, icon('album'), el('span', {}, t('viewer.albumPending')));
    const details = el('div', { class: 'stack' });
    const sheet = el('button', { type: 'button', class: 'btn', id: 'open-sheet', onclick: () => context.openMedia(item.id, context.viewer.album) }, icon('file'), t('viewer.sheet'));
    const panel = el('aside', { class: 'card', id: 'info', hidden: !showInfo, 'aria-label': t('media.information') },
      el('h2', {}, t('media.information')), details, item.id > 0 && sheet,
      !film && el('p', { class: 'meta' }, t('viewer.help')));
    const info = control('toggle-info', 'info', t('media.information'), () => toggleInfo());
    info.setAttribute('aria-pressed', String(showInfo));
    const toggleInfo = () => { showInfo = !showInfo; panel.hidden = !showInfo; info.setAttribute('aria-pressed', String(showInfo)); };
    // Une musique en cours se coupe sans quitter l’image ou la vidéo.
    const music = control('music-toggle', 'music', t('viewer.music'), () => context.player.command('toggle'));
    const hear = (player) => {
      music.hidden = !player?.track || player.state === 'stopped';
      music.setAttribute('aria-pressed', String(player?.state === 'playing'));
    };
    hear(context.player?.state);
    if (context.player) context.onLeave(context.player.watch(hear));
    const parts = { panel, albumButton, details, favorite };
    const reload = () => fillInfo(context, item, parts);
    const gone = () => context.dropItem(item.id);
    // Les gestes sur le fichier, au-dessus de l’image.
    const gestures = fileActions(context, { ...item, media: film ? 'video' : 'image' }, { moved: reload, gone });
    const outside = item.id < 0;
    body.stage.addEventListener('contextmenu', (event) => mediaMenu(context, { ...item, media: film ? 'video' : 'image' }, event, { done: reload, gone }));
    const frame = el('div', { class: 'frame', id: 'viewer' },
      el('div', { class: 'frame-top' },
        backButton(context.goBack),
        el('div', { class: 'toolbar', role: 'toolbar', 'aria-label': t('viewer.tools') }, ...body.tools, el('hr'),
          !outside && favorite, ...gestures.map((one) => control(one.id, one.icon, one.label, one.run)), !outside && el('hr'),
          music, info),
        !outside && albumButton),
      el('div', { class: 'frame-body' }, body.stage, panel),
      body.bar);
    context.onLeave(() => body.leave?.());
    keepFullscreen(frame);
    if (item.id > 0) context.markOpened(item.id);
    context.onKey((key, event) => {
      if (event.shiftKey && body.pan?.(key)) return true;
      const actions = {
        ArrowLeft: () => go(-1),
        ArrowRight: () => go(1),
        f: fullscreen,
        i: toggleInfo,
        s: favorite.state.toggle,
        Escape: () => (isFullscreen() ? fullscreen() : context.goBack()),
        ...body.keys,
      };
      actions[key]?.();
      return key in actions;
    });
    showCapsule();
    reload();
    if (route?.take()) body.play();
    return [frame];
  },
};
