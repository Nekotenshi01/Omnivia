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
