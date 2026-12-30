// Textes centralisés (LOC-03). Le français est la langue de repli.
import fr from './i18n/fr.js';
import en from './i18n/en.js';

const DICTIONARIES = { fr, en };
let language = 'fr';

export const t = (key, values = {}) => {
  const text = DICTIONARIES[language][key] ?? fr[key] ?? key;
  return text.replace(/\{(\w+)\}/g, (match, name) => values[name] ?? match);
};

export function setLanguage(next) {
  language = next in DICTIONARIES ? next : 'fr';
  document.documentElement.lang = language;
  document.querySelectorAll('[data-i18n]').forEach((node) => { node.textContent = t(node.dataset.i18n); });
}
