// Curseurs remplis de la couleur d’accentuation jusqu’à la boule, et volume vertical.
import { el, icon } from './dom.js';
import { t } from '../i18n.js';

/** Accorde le remplissage à la valeur ; à appeler quand le programme la change. */
export function fill(range) {
  const min = Number(range.min || 0);
  const max = Number(range.max || 100);
  range.style.setProperty('--fill', String(max > min ? (Number(range.value) - min) / (max - min) : 0));
  return range;
}

export const slider = (props) => {
  // La valeur se borne à min et max : elle se pose après eux.
  const { value = 0, ...rest } = props;
  const range = el('input', { type: 'range', ...rest });
  range.value = String(value);
  return fill(range);
};

document.addEventListener('input', ({ target }) => { if (target.type === 'range') fill(target); }, true);

/** Icône du son ; la barre verticale apparaît au survol, au clavier ou au toucher. */
export const volumeControl = (value) => el('span', { class: 'volume-pop' },
  el('button', { type: 'button', class: 'btn ghost icon-only', id: 'volume-button', 'aria-label': t('viewer.volume') }, icon('volume')),
  el('span', { class: 'volume-panel' }, slider({ id: 'volume', class: 'volume', min: '0', max: '1', step: '0.05', value, 'aria-label': t('viewer.volume'), 'aria-orientation': 'vertical', 'aria-valuetext': percent(value) })));

const percent = (value) => `${Math.round(value * 100)} %`;

export function showVolume(value) {
  const range = document.getElementById('volume');
  if (!range) return;
  range.value = String(value);
  range.setAttribute('aria-valuetext', percent(value));
  fill(range);
}

// Échap ferme la barre avant d’agir sur l’écran.
addEventListener('keydown', (event) => {
  if (event.key !== 'Escape' || !document.activeElement?.closest('.volume-pop')) return;
  event.stopPropagation();
  document.activeElement.blur();
}, true);
