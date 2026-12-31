// Diaporama d’un album : préparation, puis défilement.
import { command } from '../components/capsule.js';
import { faultPage } from '../components/faults.js';
import { el, icon } from '../components/dom.js';
import { segmented } from '../components/tiles.js';
import { isFullscreen, keepFullscreen, setFullscreen } from '../components/player.js';
import { t } from '../i18n.js';

const DELAYS = [3, 5, 10, 20];
const choice = { recursive: true, order: 'name', delay: 5 };

const shuffle = (list) => {
  const out = [...list];
  for (let i = out.length - 1; i > 0; i -= 1) {
    const j = Math.floor(Math.random() * (i + 1));
    [out[i], out[j]] = [out[j], out[i]];
  }
  return out;
};

const row = (label, control) => el('div', { class: 'setting-row' }, el('b', {}, label), control);

function setup(context) {
  const count = el('div', { class: 'meta', id: 'slide-count', role: 'status' });
  const start = el('button', { type: 'button', class: 'btn primary', id: 'start', disabled: true }, icon('play'), t('slideshow.start'));
  let request = 0;
  const refresh = async () => {
    const mine = ++request;
    start.disabled = true;
    const slides = await context.actions.load(count, 'get_slides', { folder: context.slideshow.folder, recursive: choice.recursive, order: choice.order === 'date' ? 'date' : 'name' }, refresh);
    if (mine !== request || !slides) return;
    count.textContent = t('slideshow.count', { count: slides.length });
    start.disabled = !slides.length;
    start.onclick = () => context.runSlideshow(slides, choice.order === 'random');
  };
  const sub = el('button', { type: 'button', class: choice.recursive ? 'switch is-active' : 'switch', role: 'switch', id: 'recursive', 'aria-checked': String(choice.recursive), 'aria-label': t('slideshow.recursive') });
  sub.addEventListener('ds:switch', ({ detail }) => { choice.recursive = detail.on; refresh(); });
  refresh();
  context.header({ title: t('slideshow.open'), subtitle: context.slideshow.name });
  return [el('section', { class: 'card', id: 'slideshow-setup' },
    row(t('slideshow.recursive'), sub),
    row(t('slideshow.order'), segmented([['name', t('slideshow.byName')], ['date', t('slideshow.byDate')], ['random', t('slideshow.random')]], choice.order, (value) => { choice.order = value; refresh(); }, { id: 'order', label: t('slideshow.order') })),
    row(t('slideshow.delay'), segmented(DELAYS.map((s) => [s, `${s} s`]), choice.delay, (value) => { choice.delay = value; }, { id: 'delay', label: t('slideshow.delay') })),
    count,
    el('div', { class: 'actions' }, start))];
}

function running(context) {
  const ordered = context.slideshow.slides;
  let { random } = context.slideshow;
  let list = random ? shuffle(ordered) : ordered;
  let at = context.slideshow.at;
  let playing = true;
  let timer = null;
  let done = false;
  const image = el('img', { alt: '' });
  const broken = Object.assign(faultPage('image_unreadable', { id: 'unreadable' }), { hidden: true });
  const stage = el('div', { class: 'stage', id: 'stage' }, image, broken);
  const frame = el('div', { class: 'frame', id: 'slideshow' }, el('div', { class: 'frame-body' }, stage));
  const quit = () => context.closeSlideshow(list[at]);
  const fullscreen = () => setFullscreen(context.invoke, frame, !isFullscreen()).then(showCapsule);
  const schedule = () => {
    clearTimeout(timer);
    if (playing && !done) timer = setTimeout(() => go(1), choice.delay * 1000);
  };
  // La musique accompagne souvent un diaporama : elle se coupe d’ici.
  const sound = () => { const player = context.player?.state; return player?.track && player.state !== 'stopped' ? player.state : null; };
  let heard = sound();
  if (context.player) context.onLeave(context.player.watch(() => { if (heard !== sound()) { heard = sound(); showCapsule(); } }));
  function showCapsule() {
    context.capsule('slideshow', {
      context: [
        Object.assign(command('quit', 'back', t('action.back')), { className: 'btn icon-only back' }),
        el('div', { id: 'slide-position' },
          el('span', { class: 'capsule-title' }, list[at].name),
          el('span', { class: 'meta' }, t('viewer.position', { index: at + 1, total: list.length }))),
      ],
      main: [
        command('slide-previous', 'left', t('viewer.previous')),
        command('slide-pause', playing ? 'pause' : 'play', t(playing ? 'viewer.pause' : 'viewer.play'), { round: true }),
        command('slide-next', 'right', t('viewer.next')),
      ],
      tools: [
        ...(sound() ? [command('slide-music', 'music', t('viewer.music'), { pressed: sound() === 'playing' })] : []),
        command('slide-random', 'shuffle', t('slideshow.random'), { pressed: random }),
        command('slide-full', 'full', t('viewer.fullscreen'), { pressed: isFullscreen(), optional: true }),
      ],
    }, { quit, 'slide-music': () => context.player.command('toggle'), 'slide-previous': () => go(-1), 'slide-pause': toggle, 'slide-next': () => go(1), 'slide-random': mix, 'slide-full': fullscreen });
  }
  function show() {
    const slide = list[at];
    clearTimeout(timer);
    // Le délai court à partir de l’image affichée, pas de la demande.
    const settle = (ok) => () => { image.hidden = !ok; broken.hidden = ok; schedule(); };
    image.onload = settle(true);
    image.onerror = settle(false);
    image.alt = slide.name;
    image.src = context.source(slide.id, slide.modified);
    const next = list[(at + 1) % list.length];
    new Image().src = context.source(next.id, next.modified);
    showCapsule();
  }
  const go = (step) => { at = (at + step + list.length) % list.length; show(); };
  function toggle() {
    playing = !playing;
    showCapsule();
    schedule();
  }
  function mix() {
    random = !random;
    const current = list[at];
    list = random ? shuffle(ordered) : ordered;
    at = list.indexOf(current);
    show();
  }
  context.onLeave(() => { done = true; clearTimeout(timer); });
  keepFullscreen(frame);
  context.onKey((key) => {
    const actions = {
      ArrowLeft: () => go(-1),
      ArrowRight: () => go(1),
      ' ': toggle,
      f: fullscreen,
      Escape: () => (isFullscreen() ? fullscreen() : quit()),
    };
    actions[key]?.();
    return key in actions;
  });
  show();
  return [frame];
}

export default {
  render: (context) => (context.slideshow.slides ? running(context) : setup(context)),
};
