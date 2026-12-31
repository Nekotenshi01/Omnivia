// Ordre de lecture et boucle des vidéos de la liste ouverte, comme pour la musique.
// Les deux choix valent jusqu’à la fermeture d’Omnivia.
import { t } from '../i18n.js';
import { command } from './capsule.js';
import { control } from './player.js';

/** Le bouton « aléatoire » passe d’un ordre au suivant, le bouton « boucle » d’une boucle à la suivante. */
export const ORDERS = ['off', 'random', 'least', 'favorites'];
export const REPEATS = ['off', 'all', 'one'];
export const ORDER_ICONS = { off: 'shuffle', random: 'shuffle', least: 'least', favorites: 'star' };
export const REPEAT_ICONS = { off: 'repeat', all: 'repeat', one: 'repeat-one' };
const after = (choices, one) => choices[(choices.indexOf(one) + 1) % choices.length];

let order = 'off';
let repeat = 'off';
// La vidéo suivante se lance seule quand la lecture s’enchaîne.
let chained = false;
// Liste mélangée une fois, pour que « précédent » revienne sur ses pas.
let mixed = { list: null, ids: [] };

const orderLabel = () => t(order === 'least' ? 'order.leastVideos' : `order.${order}`);
const repeatLabel = () => t(repeat === 'one' ? 'player.repeat.video' : `player.repeat.${repeat}`);

const facts = (context, ids) => context.invoke('get_facts', { ids }).catch(() => ids.map(() => ({ plays: 0, favorite: false })));

/** Les vidéos de la liste, la courante en tête puis les autres au hasard. */
async function mix(context, list, current) {
  if (mixed.list === list && mixed.order === order && mixed.ids.includes(current)) return mixed.ids;
  const others = list.filter((item) => item.media === 'video' && item.id !== current).map((item) => item.id);
  for (let i = others.length - 1; i > 0; i -= 1) {
    const j = Math.floor(Math.random() * (i + 1));
    [others[i], others[j]] = [others[j], others[i]];
  }
  if (order === 'least') {
    const plays = new Map((await facts(context, others)).map((fact, i) => [others[i], fact.plays]));
    // Tri stable : le hasard départage les vidéos autant vues.
    others.sort((a, b) => plays.get(a) - plays.get(b));
  }
  mixed = { list, order, ids: [current, ...others] };
  return mixed.ids;
}

/** Place de la vidéo à ouvrir ; `null` : la lecture s’arrête. `ended` : la vidéo est allée à son terme. */
async function beyond(context, { list, index }, step, ended) {
  const current = list[index].id;
  const plain = list.filter((item) => item.media === 'video').map((item) => item.id);
  // Une vidéo seule parmi des images n’a rien à mélanger.
  if (!ended && (order === 'off' || plain.length < 2)) return (index + step + list.length) % list.length;
  let ids = order === 'off' ? plain : await mix(context, list, current);
  let kept = null;
  if (order === 'favorites') {
    // Relus à chaque fois : un favori peut changer pendant la lecture.
    kept = new Set((await facts(context, ids)).flatMap((fact, i) => (fact.favorite ? [ids[i]] : [])));
    // Sans favori, la liste est lue telle quelle.
    if (!kept.size) { kept = null; ids = plain; }
  }
  const at = ids.indexOf(current);
  // En boucle, une vidéo seule se rejoue.
  for (let n = 1; n < ids.length + (ended ? 1 : 0); n += 1) {
    const next = at + step * n;
    if (ended && next >= ids.length && repeat !== 'all') return null;
    const id = ids[((next % ids.length) + ids.length) % ids.length];
    if (!kept || kept.has(id)) return list.findIndex((item) => item.id === id);
  }
  return null;
}

/** Enchaînement des vidéos depuis la visionneuse. `video` : celle affichée ; `redraw` : un choix a changé. */
export function createRoute(context, video, redraw) {
  const { list, index } = context.viewer;
  let left = false;
  context.onLeave(() => { left = true; });

  async function go(step, ended = false) {
    const playing = ended || (order !== 'off' && video.playing);
    const next = await beyond(context, context.viewer, step, ended);
    // Un autre écran a pu s’ouvrir pendant la recherche.
    if (left || next === null) return;
    if (next === index && ended) { video.replay(); return; }
    chained = playing;
    context.showItem(next);
  }
  async function nextOrder() {
    order = after(ORDERS, order);
    redraw();
    if (order !== 'favorites') return;
    const known = await facts(context, list.filter((item) => item.media === 'video').map((item) => item.id));
    if (!left && order === 'favorites' && !known.some((fact) => fact.favorite)) context.actions.warn(t('order.noFavoriteVideo'));
  }
  const nextRepeat = () => { repeat = after(REPEATS, repeat); redraw(); };

  // En fenêtre étroite, la Capsule n’a pas la place : les deux boutons rejoignent l’avancement.
  const narrow = [control('narrow-order', 'shuffle', '', nextOrder), control('narrow-repeat', 'repeat', '', nextRepeat)];
  return {
    go,
    narrow,
    /** La vidéo est finie : boucle, suite de la liste, ou arrêt. */
    ended() {
      if (repeat === 'one') video.replay();
      else if (repeat === 'all' || order !== 'off') go(1, true);
    },
    /** Vrai une seule fois, pour la vidéo ouverte par l’enchaînement. */
    take() { const now = chained; chained = false; return now; },
    show() {
      [[ORDER_ICONS[order], orderLabel(), order], [REPEAT_ICONS[repeat], repeatLabel(), repeat]].forEach(([icon, label, mode], i) => {
        narrow[i].querySelector('use').setAttribute('href', `#i-${icon}`);
        narrow[i].dataset.tip = label;
        narrow[i].setAttribute('aria-label', label);
        narrow[i].setAttribute('aria-pressed', String(mode !== 'off'));
      });
    },
    buttons: () => [
      command('order', ORDER_ICONS[order], orderLabel(), { pressed: order !== 'off', optional: true }),
      command('loop', REPEAT_ICONS[repeat], repeatLabel(), { pressed: repeat !== 'off', optional: true }),
    ],
    on: { order: nextOrder, loop: nextRepeat },
  };
}
