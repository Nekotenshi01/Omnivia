// Diaporama d’un album : préparation, puis défilement.
import { el, icon } from '../components/dom.js';
import { control, isFullscreen, keepFullscreen, setFullscreen } from '../components/player.js';
import { t } from '../i18n.js';

const DELAYS = [3, 5, 10, 20];
const IDLE_MS = 3000;
const choice = { recursive: true, order: 'name', delay: 5 };

const shuffle = (list) => {
  const out = [...list];
  for (let i = out.length - 1; i > 0; i -= 1) {
    const j = Math.floor(Math.random() * (i + 1));
    [out[i], out[j]] = [out[j], out[i]];
  }
  return out;
};

function segmented(label, id, options, current, onPick) {
  const box = el('div', { class: 'segmented', role: 'group', id });
  const mark = (value) => box.querySelectorAll('button').forEach((b) => {
    const on = b.dataset.value === String(value);
    b.classList.toggle('is-active', on);
    b.setAttribute('aria-pressed', String(on));
  });
  box.append(...options.map(([value, text]) => el('button', { type: 'button', 'data-value': String(value), onclick: () => { onPick(value); mark(value); window.dispatchEvent(new Event('resize')); } }, text)));
  mark(current);
  return el('div', { class: 'setting-row' }, el('b', {}, label), box);
}

function setup(context) {
  const count = el('p', { class: 'meta', id: 'slide-count', role: 'status' });
  const start = el('button', { type: 'button', class: 'btn primary', id: 'start', disabled: true }, t('slideshow.start'));
  let request = 0;
  const refresh = async () => {
    const mine = ++request;
    start.disabled = true;
    const slides = await context.actions.call('get_slides', { folder: context.slideshow.folder, recursive: choice.recursive, order: choice.order === 'date' ? 'date' : 'name' });
    if (mine !== request || !slides) return;
    count.textContent = t('slideshow.count', { count: slides.length });
    start.disabled = !slides.length;
    start.onclick = () => context.runSlideshow(choice.order === 'random' ? shuffle(slides) : slides);
  };
  const sub = el('button', { type: 'button', class: choice.recursive ? 'switch is-active' : 'switch', role: 'switch', id: 'recursive', 'aria-checked': String(choice.recursive), 'aria-label': t('slideshow.recursive') });
  // Le design system ne prend en charge que les interrupteurs présents au démarrage.
  sub.addEventListener('click', () => {
    choice.recursive = !choice.recursive;
    sub.classList.toggle('is-active', choice.recursive);
    sub.setAttribute('aria-checked', String(choice.recursive));
    refresh();
  });
  refresh();
  return [el('section', { class: 'card', id: 'slideshow-setup' },
    el('h2', {}, t('slideshow.title', { name: context.slideshow.name })),
    el('div', { class: 'setting-row' }, el('b', {}, t('slideshow.recursive')), sub),
    segmented(t('slideshow.order'), 'order', [['name', t('slideshow.byName')], ['date', t('slideshow.byDate')], ['random', t('slideshow.random')]], choice.order, (value) => { choice.order = value; refresh(); }),
    segmented(t('slideshow.delay'), 'delay', DELAYS.map((s) => [s, `${s} s`]), choice.delay, (value) => { choice.delay = value; }),
    count,
    el('div', { class: 'player-row' }, start, el('button', { type: 'button', class: 'btn', id: 'cancel-slideshow', onclick: context.closeSlideshow }, t('action.cancel'))))];
}

function running(context) {
  const ordered = context.slideshow.slides;
  let list = ordered;
  let at = 0;
  let playing = true;
  let random = choice.order === 'random';
  let timer = null;
  let idle = null;
  let done = false;
  const image = el('img', { alt: '' });
  const broken = el('p', { class: 'meta', id: 'unreadable', hidden: true }, t('viewer.imageUnreadable'));
  const stage = el('div', { class: 'stage', id: 'stage' }, image, broken);
  const position = el('span', { class: 'meta', id: 'slide-position' });
  const schedule = () => {
    clearTimeout(timer);
    if (playing && !done) timer = setTimeout(() => go(1), choice.delay * 1000);
  };
  const show = () => {
    const slide = list[at];
    clearTimeout(timer);
    // Le délai court à partir de l’image affichée, pas de la demande.
    const settle = (ok) => () => { image.hidden = !ok; broken.hidden = ok; schedule(); };
    image.onload = settle(true);
    image.onerror = settle(false);
    image.alt = slide.name;
    image.src = context.source(slide.id, slide.modified);
    position.textContent = `${slide.name} · ${t('viewer.position', { index: at + 1, total: list.length })}`;
    const next = list[(at + 1) % list.length];
    new Image().src = context.source(next.id, next.modified);
  };
  const go = (step) => { at = (at + step + list.length) % list.length; show(); };
  const pause = control('slide-pause', 'pause', t('viewer.pause'), () => toggle());
  const toggle = () => {
    playing = !playing;
    pause.replaceChildren(icon(playing ? 'pause' : 'play'));
    pause.setAttribute('aria-label', t(playing ? 'viewer.pause' : 'viewer.play'));
    pause.dataset.tip = pause.getAttribute('aria-label');
    schedule();
  };
  const mix = control('slide-random', 'shuffle', t('slideshow.random'), () => {
    random = !random;
    const current = list[at];
    list = random ? shuffle(ordered) : ordered;
    at = list.indexOf(current);
    mix.setAttribute('aria-pressed', String(random));
    mix.classList.toggle('primary', random);
    show();
  });
  mix.setAttribute('aria-pressed', String(random));
  mix.classList.toggle('primary', random);
  const bar = el('div', { class: 'player-bar' }, el('div', { class: 'player-row' },
    control('slide-previous', 'prev', t('viewer.previous'), () => go(-1)),
    pause,
    control('slide-next', 'next', t('viewer.next'), () => go(1)),
    position,
    mix,
    control('slide-full', 'full', t('viewer.fullscreen'), () => setFullscreen(context.invoke, frame, !isFullscreen())),
    el('button', { type: 'button', class: 'btn', id: 'quit', onclick: context.closeSlideshow }, t('slideshow.quit'))));
  const frame = el('div', { class: 'player-frame', id: 'slideshow' }, stage, bar);
  // En plein écran, la barre s’efface quand la souris ne bouge plus.
  const wake = () => {
    frame.classList.remove('is-idle');
    clearTimeout(idle);
    idle = setTimeout(() => frame.classList.add('is-idle'), IDLE_MS);
  };
  frame.addEventListener('pointermove', wake);
  context.onLeave(() => { done = true; clearTimeout(timer); clearTimeout(idle); });
  keepFullscreen(frame);
  context.onKey((key) => {
    const actions = {
      ArrowLeft: () => go(-1),
      ArrowRight: () => go(1),
      ' ': toggle,
      f: () => setFullscreen(context.invoke, frame, !isFullscreen()),
      Escape: () => (isFullscreen() ? setFullscreen(context.invoke, frame, false) : context.closeSlideshow()),
    };
    actions[key]?.();
    wake();
    return key in actions;
  });
  wake();
  show();
  return [el('section', { class: 'card' }, frame)];
}

export default {
  render: (context) => (context.slideshow.slides ? running(context) : setup(context)),
};
