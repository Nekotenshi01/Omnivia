// Textes centralisés (LOC-03). Le français est la langue de repli.
import fr from './i18n/fr.js';
import en from './i18n/en.js';

const DICTIONARIES = { fr, en };
let language = 'fr';

export const t = (key, values = {}) => {
  const text = DICTIONARIES[language][key] ?? fr[key] ?? key;
  return text
    // {nombre|singulier|pluriel} : en français, zéro est au singulier.
    .replace(/\{(\w+)\|([^|}]*)\|([^}]*)\}/g, (match, name, one, many) => (new Intl.PluralRules(language).select(Number(values[name])) === 'one' ? one : many))
    .replace(/\{(\w+)\}/g, (match, name) => (typeof values[name] === 'number' ? values[name].toLocaleString(language) : values[name] ?? match));
};

/** « Retirer : D:\\Photos » : une action et ce qu’elle vise. */
export const named = (action, name) => t('named', { action, name });

export function setLanguage(next) {
  language = next in DICTIONARIES ? next : 'fr';
  document.documentElement.lang = language;
  document.querySelectorAll('[data-i18n]').forEach((node) => { node.textContent = t(node.dataset.i18n); });
}
