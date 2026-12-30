// Impression d’une image : l’aperçu et l’imprimante suivent la même mise en page.
import { el, icon } from '../components/dom.js';
import { banner } from '../components/states.js';
import { t } from '../i18n.js';

const FITS = ['contain', 'cover', 'actual'];

function build(context, host, info, printers) {
  const { id, modified } = context.tool;
  const sheet = el('div', { class: 'sheet', id: 'sheet' });
  const status = el('div', { id: 'print-status', 'aria-live': 'polite' });
  const printer = el('select', { id: 'printer' }, ...printers.map((p) => el('option', { value: p.name }, p.problem ? `${p.name} (${t(`print.${p.problem}`)})` : p.name)));
  printer.value = (printers.find((p) => p.default) ?? printers[0])?.name ?? '';
  const paper = el('select', { id: 'paper' });
  const copies = el('input', { type: 'number', class: 'num', id: 'copies', min: '1', max: '99', value: '1' });
  const fit = el('select', { id: 'fit' }, ...FITS.map((value) => el('option', { value }, t(`print.fit.${value}`))));
  const margin = el('input', { type: 'number', class: 'num', id: 'margin', min: '0', max: '100', value: '10' });
  let landscape = info.width > info.height;
  let papers = [];
  let ticket = 0;

  const send = el('button', { type: 'button', class: 'btn primary', id: 'print-send' }, icon('print'), t('print.send'));
  const advanced = el('button', { type: 'button', class: 'btn', id: 'printer-settings' }, t('print.settings'));
  const orientations = ['portrait', 'landscape'].map((value) => el('button', {
    type: 'button', class: 'btn', id: value,
    onclick: () => { landscape = value === 'landscape'; draw(); },
  }, t(`print.${value}`)));

  async function draw() {
    orientations.forEach((button, i) => {
      button.classList.toggle('primary', landscape === (i === 1));
      button.setAttribute('aria-pressed', String(landscape === (i === 1)));
    });
    const chosen = papers.find((p) => String(p.id) === paper.value);
    const problem = printers.find((p) => p.name === printer.value)?.problem;
    send.disabled = !chosen || !!problem;
    advanced.disabled = !chosen;
    status.replaceChildren(...(problem ? [banner('warning', t('error.printer_offline'))] : []));
    if (!chosen) return;
    const mine = ++ticket;
    let layout;
    try {
      layout = await context.invoke('print_layout', { image: [info.width, info.height], paper: [chosen.width, chosen.height], landscape, margin: Number(margin.value) || 0, fit: fit.value });
    } catch (code) {
      send.disabled = true;
      sheet.replaceChildren();
      status.replaceChildren(banner('warning', t(`error.${code}`)));
      return;
    }
    if (mine !== ticket) return;
    const [pw, ph] = layout.page;
    const [x, y, w, h] = layout.target;
    const [sx, sy, sw, sh] = layout.source;
    sheet.style.aspectRatio = `${pw} / ${ph}`;
    // Largeur bornée pour que la feuille tienne en hauteur sans être déformée.
    sheet.style.width = `min(100%, ${(70 * pw) / ph}vh)`;
    const area = el('div', { class: 'sheet-area' }, el('img', { alt: t('print.preview'), src: context.thumb(id, 1024, modified) }));
    Object.assign(area.style, { left: `${(x / pw) * 100}%`, top: `${(y / ph) * 100}%`, width: `${(w / pw) * 100}%`, height: `${(h / ph) * 100}%` });
    Object.assign(area.firstChild.style, { width: `${100 / sw}%`, height: `${100 / sh}%`, left: `${(-sx / sw) * 100}%`, top: `${(-sy / sh) * 100}%` });
    sheet.replaceChildren(area);
    sheet.dataset.page = `${Math.round(pw)}x${Math.round(ph)}`;
  }

  async function choosePrinter() {
    papers = [];
    paper.replaceChildren();
    if (printer.value) {
      try {
        papers = await context.invoke('get_papers', { printer: printer.value });
      } catch (code) {
        context.actions.warn(t(`error.${code}`));
      }
    }
    paper.replaceChildren(...papers.map((p) => el('option', { value: String(p.id) }, p.name)));
    // A4 (numéro 9 de Windows) s’il existe.
    paper.value = String((papers.find((p) => p.id === 9) ?? papers[0])?.id ?? '');
    draw();
  }

  printer.addEventListener('change', choosePrinter);
  [paper, fit].forEach((node) => node.addEventListener('change', draw));
  margin.addEventListener('input', draw);
  advanced.addEventListener('click', () => context.actions.call('printer_settings', { printer: printer.value }));
  send.addEventListener('click', async () => {
    send.disabled = true;
    const order = { printer: printer.value, paper: Number(paper.value), landscape, margin: Number(margin.value) || 0, fit: fit.value, copies: Math.trunc(Number(copies.value)) || 0 };
    try {
      await context.invoke('print_image', { id, order });
      status.replaceChildren(banner('success', t('print.queued')));
    } catch (code) {
      status.replaceChildren(banner('warning', t(`error.${code}`)));
    }
    send.disabled = false;
  });

  const field = (label, node) => el('label', { class: 'field' }, el('span', {}, label), node);
  host.replaceChildren(
    el('div', { class: 'actions' }, el('button', { type: 'button', class: 'btn', id: 'back', onclick: context.closeTool }, t('action.back'))),
    el('div', { class: 'editor' },
      el('section', { class: 'card' }, el('h2', {}, info.name), sheet, el('p', { class: 'meta' }, t('print.previewHelp'))),
      el('section', { class: 'card' }, el('h3', {}, t('print.title')),
        printers.length ? null : banner('warning', t('print.none')),
        field(t('print.printer'), printer),
        field(t('print.copies'), copies),
        field(t('print.paper'), paper),
        el('div', { class: 'player-row start', role: 'group', 'aria-label': t('print.orientation') }, ...orientations),
        field(t('print.fitting'), fit),
        field(t('print.margins'), margin),
        el('div', { class: 'actions' }, advanced),
        el('div', { class: 'actions' }, send),
        status,
        el('p', { class: 'meta' }, t('print.disclaimer')))));
  choosePrinter();
}

export default {
  render: (context) => {
    const host = el('div', { class: 'stack' });
    Promise.all([context.actions.call('edit_open', { id: context.tool.id }), context.actions.call('get_printers')]).then(([info, printers]) => {
      if (info && printers) build(context, host, info, printers);
      else host.replaceChildren(el('div', { class: 'actions' }, el('button', { type: 'button', class: 'btn', id: 'back', onclick: context.closeTool }, t('action.back'))));
    });
    return [host];
  },
};
