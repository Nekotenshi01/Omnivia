// Mise en forme des tailles et des dates selon la langue choisie.
import { t } from '../i18n.js';

const UNITS = ['unit.b', 'unit.kb', 'unit.mb', 'unit.gb', 'unit.tb'];

export function size(bytes) {
  let value = bytes;
  let unit = 0;
  while (value >= 1024 && unit < UNITS.length - 1) { value /= 1024; unit += 1; }
  return `${value.toLocaleString(document.documentElement.lang, { maximumFractionDigits: 1 })} ${t(UNITS[unit])}`;
}

export const date = (seconds) => new Date(seconds * 1000).toLocaleDateString(document.documentElement.lang);

/** « AAAA », « AAAA-MM-JJ » ou « AAAA-MM-JJ hh:mm:ss », affiché selon la langue. */
export function mediaDate(text) {
  if (!text || text.length < 10) return text ?? '';
  const [year, month, day] = text.slice(0, 10).split('-').map(Number);
  const shown = new Date(year, month - 1, day).toLocaleDateString(document.documentElement.lang);
  return text.length > 10 ? `${shown} ${text.slice(11)}` : shown;
}

/** Titre d’un groupe de fichiers : « Décembre 2026 », ou l’année seule si le mois manque. */
export function month(text) {
  if (!text || text.length < 7) return text || t('date.unknown');
  const [year, number] = text.slice(0, 7).split('-').map(Number);
  const label = new Date(year, number - 1, 1).toLocaleDateString(document.documentElement.lang, { month: 'long', year: 'numeric' });
  return label.charAt(0).toUpperCase() + label.slice(1);
}
