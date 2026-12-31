// Retouche : l’aperçu est calculé par le programme, l’original reste intact.
import { once } from '../components/dialog.js';
import { el } from '../components/dom.js';
import { control } from '../components/player.js';
import { t } from '../i18n.js';

const SLIDERS = ['brightness', 'contrast', 'saturation', 'temperature', 'exposure', 'sharpness'];
const RATIOS = [['free', null], ['1:1', 1], ['4:3', 4 / 3], ['3:2', 3 / 2], ['16:9', 16 / 9]];
const FORMATS = [['jpeg', 'JPEG'], ['png', 'PNG'], ['webp', 'WebP'], ['tiff', 'TIFF'], ['bmp', 'BMP']];
const DELAY_MS = 120;

const neutral = () => ({ turns: 0, flip_horizontal: false, flip_vertical: false, crop: null, resize: null, ...Object.fromEntries(SLIDERS.map((name) => [name, 0])) });

function build(context, host, info) {
  const { id } = context.tool;
  let edit = neutral();
  let ratio = null;
  let timer = null;
  let ticket = 0;
  let original = null;
  let current = null;

  const image = el('img', { alt: t('editor.preview'), id: 'edit-image', draggable: false });
  const box = el('div', { class: 'crop-box', hidden: true });
  const frame = el('div', { class: 'crop-frame', id: 'crop-frame' }, image, box);

  const load = async (settings) => {
    const bytes = await context.invoke('edit_preview', { id, edit: settings });
    return URL.createObjectURL(new Blob([bytes], { type: 'image/jpeg' }));
  };
  const show = (url) => { image.src = url; };
  // Le cadre est dessiné par la page : l’aperçu montre l’image entière.
  const preview = () => {
    clearTimeout(timer);
    timer = setTimeout(async () => {
      const mine = ++ticket;
      try {
        const url = await load({ ...edit, crop: null, resize: null });
        if (mine !== ticket) { URL.revokeObjectURL(url); return; }
        if (current) URL.revokeObjectURL(current);
        current = url;
        show(url);
        frame.dataset.shown = String(mine);
      } catch (code) {
        context.actions.warn(t(`error.${code}`));
      }
    }, DELAY_MS);
  };
  context.onLeave(() => {
    clearTimeout(timer);
    ticket += 1;
    [current, original].forEach((url) => url && URL.revokeObjectURL(url));
  });

  /** Taille de l’image tournée, puis de la partie gardée. */
  const turned = () => (edit.turns % 2 ? [info.height, info.width] : [info.width, info.height]);
  const kept = () => {
    const [w, h] = turned();
    return edit.crop ? [Math.max(1, Math.round(edit.crop.width * w)), Math.max(1, Math.round(edit.crop.height * h))] : [w, h];
  };

  const width = el('input', { type: 'number', class: 'num', id: 'resize-width', min: '1', max: '20000' });
  const height = el('input', { type: 'number', class: 'num', id: 'resize-height', min: '1', max: '20000' });
  const sizes = () => {
    const [w, h] = edit.resize ?? kept();
    width.value = String(w);
    height.value = String(h);
  };
  const resize = (side) => {
    const [w, h] = kept();
    const value = Math.round(Number(side === 0 ? width.value : height.value));
    if (!(value >= 1)) { edit.resize = null; sizes(); return; }
    edit.resize = side === 0 ? [value, Math.max(1, Math.round((value * h) / w))] : [Math.max(1, Math.round((value * w) / h)), value];
    sizes();
  };
  width.addEventListener('change', () => resize(0));
  height.addEventListener('change', () => resize(1));

  const drawCrop = () => {
    const { crop } = edit;
    box.hidden = !crop;
    if (crop) Object.assign(box.style, { left: `${crop.x * 100}%`, top: `${crop.y * 100}%`, width: `${crop.width * 100}%`, height: `${crop.height * 100}%` });
    sizes();
  };
  const setRatio = (value, button) => {
    ratio = value;
    ratios.querySelectorAll('.btn').forEach((other) => other.classList.toggle('primary', other === button));
    const [w, h] = turned();
    // Le plus grand cadre centré de ce format.
    const wide = value ? Math.min(1, (value * h) / w) : 0.8;
    const tall = value ? Math.min(1, w / (value * h)) : 0.8;
    edit.crop = { x: (1 - wide) / 2, y: (1 - tall) / 2, width: wide, height: tall };
    edit.resize = null;
    drawCrop();
  };

  // Glisser dans le cadre le déplace ; ailleurs, en dessine un nouveau.
  let drag = null;
  const point = (event) => {
    const area = image.getBoundingClientRect();
    const clamp = (v) => Math.min(1, Math.max(0, v));
    return [clamp((event.clientX - area.left) / area.width), clamp((event.clientY - area.top) / area.height)];
  };
  frame.addEventListener('pointerdown', (event) => {
    const [x, y] = point(event);
    const { crop } = edit;
    const inside = crop && x > crop.x && x < crop.x + crop.width && y > crop.y && y < crop.y + crop.height;
    drag = inside ? { move: [x - crop.x, y - crop.y] } : { from: [x, y] };
    frame.setPointerCapture(event.pointerId);
  });
  frame.addEventListener('pointermove', (event) => {
    if (!drag) return;
    const [x, y] = point(event);
    if (drag.move) {
      const { width: w, height: h } = edit.crop;
      edit.crop = { x: Math.min(1 - w, Math.max(0, x - drag.move[0])), y: Math.min(1 - h, Math.max(0, y - drag.move[1])), width: w, height: h };
    } else {
      const [fx, fy] = drag.from;
      let w = Math.abs(x - fx);
      let h = Math.abs(y - fy);
      if (ratio) {
        const [iw, ih] = turned();
        const room = [x < fx ? fx : 1 - fx, y < fy ? fy : 1 - fy];
        w = Math.min(w, room[0], (room[1] * ih * ratio) / iw);
        h = (w * iw) / (ratio * ih);
      }
      if (w < 0.02 || h < 0.02) return;
      edit.crop = { x: x < fx ? fx - w : fx, y: y < fy ? fy - h : fy, width: w, height: h };
    }
    edit.resize = null;
    drawCrop();
  });
  ['pointerup', 'pointercancel'].forEach((name) => frame.addEventListener(name, () => { drag = null; }));

  const shape = (change) => {
    change();
    // Le cadre ne suit pas une rotation ou un retournement : on repart sans.
    edit.crop = null;
    edit.resize = null;
    drawCrop();
    preview();
  };

  const sliders = SLIDERS.map((name) => {
    const input = el('input', { type: 'range', id: `edit-${name}`, min: name === 'sharpness' ? '0' : '-100', max: '100', step: '1', value: '0' });
    const value = el('span', { class: 'meta' }, '0');
    input.addEventListener('input', () => { edit[name] = Number(input.value); value.textContent = input.value; preview(); });
    return { input, value, node: el('label', { class: 'slider' }, el('span', { class: 'player-row start' }, el('span', { class: 'grow' }, t(`editor.${name}`)), value), input) };
  });

  const ratios = el('div', { class: 'player-row start' },
    ...RATIOS.map(([label, value]) => el('button', { type: 'button', class: 'btn', 'data-ratio': label, onclick: (event) => setRatio(value, event.currentTarget) }, label === 'free' ? t('editor.free') : label)),
    el('button', { type: 'button', class: 'btn ghost', id: 'no-crop', onclick: () => { edit.crop = null; edit.resize = null; drawCrop(); } }, t('editor.noCrop')));

  const compare = el('button', { type: 'button', class: 'btn', id: 'compare' }, t('editor.compare'));
  let comparing = false;
  const see = async () => {
    if (comparing) return;
    comparing = true;
    original ??= await load(neutral());
    if (comparing) { show(original); box.hidden = true; }
  };
  const back = () => {
    if (!comparing) return;
    comparing = false;
    if (current) show(current);
    box.hidden = !edit.crop;
  };
  compare.addEventListener('pointerdown', see);
  ['pointerup', 'pointerleave', 'pointercancel', 'blur', 'keyup'].forEach((name) => compare.addEventListener(name, back));
  compare.addEventListener('keydown', (event) => { if (event.key === ' ' || event.key === 'Enter') see(); });

  const reset = () => {
    edit = neutral();
    ratio = null;
    ratios.querySelectorAll('.btn').forEach((b) => b.classList.remove('primary'));
    sliders.forEach(({ input, value }) => { input.value = '0'; value.textContent = '0'; });
    drawCrop();
    preview();
  };

  const format = el('select', { id: 'edit-format' }, ...FORMATS.map(([value, label]) => el('option', { value }, label)));
  format.value = info.format;
  const name = el('input', { type: 'text', id: 'edit-name', maxLength: 200 });
  name.value = info.copy;
  const save = async () => {
    const saved = await context.actions.call('edit_save', { id, edit, format: format.value, name: name.value });
    if (!saved) return;
    context.actions.notify([t('editor.saved', { name: saved.name }), ...saved.warnings.map((w) => t(`warning.${w}`))].join(' '));
  };

  const card = (title, ...children) => el('section', { class: 'card' }, el('h3', {}, title), ...children);
  host.replaceChildren(
    el('div', { class: 'actions' }, el('button', { type: 'button', class: 'btn', id: 'back', onclick: context.closeTool }, t('action.back'))),
    el('div', { class: 'editor' },
      el('section', { class: 'card' }, el('h2', {}, info.name), el('div', { class: 'crop-area' }, frame),
        el('div', { class: 'player-row start' }, compare, el('button', { type: 'button', class: 'btn ghost', id: 'reset', onclick: reset }, t('editor.reset')))),
      el('div', { class: 'stack' },
        card(t('editor.shape'),
          el('div', { class: 'player-row start' },
            control('turn-left', 'rotate-left', t('editor.turnLeft'), () => shape(() => { edit.turns = (edit.turns + 3) % 4; })),
            control('turn-right', 'rotate-right', t('editor.turnRight'), () => shape(() => { edit.turns = (edit.turns + 1) % 4; })),
            control('flip-h', 'flip-h', t('editor.flipHorizontal'), () => shape(() => { edit.flip_horizontal = !edit.flip_horizontal; })),
            control('flip-v', 'flip-v', t('editor.flipVertical'), () => shape(() => { edit.flip_vertical = !edit.flip_vertical; }))),
          el('p', { class: 'meta' }, t('editor.cropHelp')),
          ratios),
        card(t('editor.adjust'), ...sliders.map((s) => s.node)),
        card(t('editor.saveTitle'),
          el('div', { class: 'player-row start' },
            el('label', { class: 'field' }, el('span', {}, t('editor.width')), width),
            el('label', { class: 'field' }, el('span', {}, t('editor.height')), height)),
          el('p', { class: 'meta' }, t('editor.proportions')),
          el('label', { class: 'field' }, el('span', {}, t('editor.format')), format),
          el('label', { class: 'field' }, el('span', {}, t('editor.copyName')), name),
          el('div', { class: 'actions' }, el('button', { type: 'button', class: 'btn primary', id: 'edit-save', onclick: once(save) }, t('editor.save'))),
          el('p', { class: 'meta' }, t('editor.safe'))))));
  sizes();
  preview();
}

export default {
  render: (context) => {
    const host = el('div', { class: 'stack' });
    context.actions.call('edit_open', { id: context.tool.id }).then((info) => {
      if (info) build(context, host, info);
      else host.replaceChildren(el('div', { class: 'actions' }, el('button', { type: 'button', class: 'btn', id: 'back', onclick: context.closeTool }, t('action.back'))));
    });
    return [host];
  },
};
