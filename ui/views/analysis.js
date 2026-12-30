// Carte « Analyse » : avancement, compteurs et fichiers non lus. Construite une
// fois par affichage puis mise à jour sur place, pour ne pas déplacer le focus.
import { el, icon } from '../components/dom.js';
import { size } from '../components/format.js';
import { t } from '../i18n.js';

const COUNTERS = [
  ['images', 'nav.images'], ['videos', 'nav.videos'], ['audios', 'nav.music'],
  ['bytes', 'index.size'], ['duplicates', 'index.duplicates'], ['missing', 'index.missing'],
  ['online', 'index.online'], ['errors', 'index.errors'], ['denied_folders', 'index.denied'],
];
const ALWAYS = ['images', 'videos', 'audios', 'bytes'];

export function analysisCard({ index, invoke, actions }) {
  const status = el('p', { role: 'status' });
  const progress = el('progress', { class: 'meter', 'aria-label': t('index.title') });
  const warning = el('div', { class: 'alert is-warning' }, icon('alert'), el('span', { class: 'grow' }, t('error.watch')));
  const counters = COUNTERS.map(([key, label]) => {
    const value = el('b', {});
    return { key, value, row: el('li', {}, el('span', { class: 'grow' }, t(label)), value) };
  });
  const start = el('button', { type: 'button', class: 'btn primary', id: 'analyze', onclick: () => actions.analysis('start_analysis') }, t('index.start'));
  const cancel = el('button', { type: 'button', class: 'btn', id: 'cancel-analysis', onclick: () => actions.analysis('cancel_analysis') }, t('index.cancel'));
  const problems = el('ul', { class: 'list', id: 'problems' });
  let shown = '';

  const node = el('section', { class: 'card stagger', id: 'analysis' },
    el('h2', {}, t('index.title')),
    status, progress, warning,
    el('ul', { class: 'list' }, ...counters.map((c) => c.row)),
    el('div', { class: 'actions' }, start, cancel),
    problems);

  const update = (next) => {
    if (!next) {
      status.textContent = t('state.loading');
      progress.hidden = true;
      warning.hidden = true;
      return;
    }
    const { status: engine, summary } = next;
    const busy = engine.phase === 'scanning' || engine.phase === 'analyzing';
    const total = summary.images + summary.videos + summary.audios;
    const text = engine.error === 'database'
      ? t('error.database')
      : t(`index.${engine.phase}`, { seen: engine.seen, done: total - summary.pending, total });
    if (status.textContent !== text) status.textContent = text;
    progress.hidden = !busy;
    // Sans total connu (parcours), la barre reste indéterminée.
    if (engine.phase === 'analyzing' && total) {
      progress.max = total;
      progress.value = total - summary.pending;
    } else {
      progress.removeAttribute('value');
    }
    warning.hidden = engine.error !== 'watch';
    cancel.disabled = !busy;
    start.disabled = busy;
    counters.forEach(({ key, value, row }) => {
      value.textContent = key === 'bytes' ? size(summary[key]) : String(summary[key]);
      row.hidden = !ALWAYS.includes(key) && !summary[key];
    });
    const signature = [summary.errors, summary.online, summary.denied_folders].join();
    if (signature !== shown) {
      shown = signature;
      invoke('get_problems').then((list) => problems.replaceChildren(...list.map((problem) =>
        el('li', {}, icon('alert'), el('span', { class: 'grow' }, problem.path, el('small', {}, t(`problem.${problem.code}`))))))).catch(() => {});
    }
  };
  update(index);
  return { node, update };
}
