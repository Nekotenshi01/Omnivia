// Paramètres. La structure est construite une seule fois pour que le design
// system y attache ses comportements ; seules les valeurs et les listes changent.
import { el, icon } from '../components/dom.js';
import { closeDialog, dialogButton, openDialog } from '../components/dialog.js';
import { named, t } from '../i18n.js';
import { rootStatus, rootText } from './locations.js';

// La première est l’accent d’Omnivia (app.css) ; le champ de couleur laisse choisir toute autre.
const ACCENTS = [['#0037ff', 'blue'], ['#0a8f8f', 'teal'], ['#7a5cff', 'violet'], ['#d6336c', 'pink'], ['#e8590c', 'orange'], ['#f2b632', 'amber']];

const segmented = (labelKey, attribute, options) => el('div', { class: 'setting-row' },
  el('b', { id: `label${attribute}`, i18n: labelKey }),
  el('div', { class: 'segmented', role: 'group', 'aria-labelledby': `label${attribute}` }, ...options.map(([value, key, text]) => el(
    'button', key ? { type: 'button', [attribute]: value, i18n: key } : { type: 'button', [attribute]: value }, ...(text ? [text] : []),
  ))));

const switchButton = (props) => el('button', { type: 'button', class: 'switch', role: 'switch', 'aria-checked': 'false', ...props });

const choice = (label, help, control) => el('div', { class: 'setting-row' },
  el('span', { class: 'grow' }, el('b', { i18n: label }), el('small', { class: 'meta', i18n: help })), control);

async function showLicense(actions) {
  const text = await actions.call('get_license', { language: document.documentElement.lang });
  if (!text) return;
  openDialog(t('settings.license'),
    el('div', { class: 'license', tabIndex: 0, role: 'document', 'aria-label': t('settings.license') }, text),
    el('div', { class: 'modal-actions' }, dialogButton(t('action.close'), closeDialog, 'primary', 'license-close')));
  document.querySelector('.license').focus();
}

const set = (id, label, on) => {
  const node = document.getElementById(id);
  node.setAttribute('aria-label', t(label));
  node.setAttribute('aria-checked', String(on));
  node.classList.toggle('is-active', on);
  return node;
};

/** Ce que Windows sait d’Omnivia : ouverture à la connexion et formats ouverts par défaut. */
export async function showIntegration(actions) {
  const now = await actions.read('get_integration');
  if (!now) return;
  set('startup', 'settings.startupOn', ['on', 'blocked'].includes(now.startup)).disabled = now.startup === 'unsupported';
  document.getElementById('startup-blocked').hidden = now.startup !== 'blocked';
  document.getElementById('formats').replaceChildren(...now.families.map(({ media, formats }) => {
    const ours = formats.filter((format) => format.ours).length;
    return el('div', { class: 'format-row', 'data-family': media },
      el('span', {}, el('b', {}, t(`formats.${media}`)), el('small', { class: 'meta' }, t('formats.count', { count: ours, total: formats.length }))),
      el('ul', { class: 'formats' }, ...formats.map(({ extension, ours: on }) => el('li', { class: on ? 'is-ours' : '', 'aria-label': t(on ? 'formats.ours' : 'formats.other', { name: extension.toUpperCase() }) }, on && icon('ok'), extension.toUpperCase()))));
  }));
}

export function buildSettings(host, actions) {
  const motion = switchButton({ id: 'motion' });
  const dateFromName = switchButton({ id: 'date-from-name' });
  const analysisNotice = switchButton({ id: 'analysis-notice' });
  const startup = switchButton({ id: 'startup' });
  const startMinimized = switchButton({ id: 'start-minimized' });
  const keepRunning = switchButton({ id: 'keep-running' });
  const roots = el('ul', { class: 'list', id: 'roots' });
  const exclusions = el('ul', { class: 'list', id: 'exclusions' });

  const patternForm = (kind, key) => {
    const input = el('input', { type: 'text', id: `add-${kind}`, maxLength: 255, autocomplete: 'off' });
    return el('form', {
      class: 'add-row',
      onsubmit: async (event) => {
        event.preventDefault();
        if (await actions.run('add_exclusion', { kind, value: input.value })) input.value = '';
      },
    },
    el('label', { class: 'field' }, el('span', { i18n: key }), input),
    el('button', { type: 'submit', class: 'btn', i18n: 'action.add' }));
  };

  host.append(
    el('section', { class: 'card' },
      el('h2', { i18n: 'settings.appearance' }),
      segmented('settings.theme', 'data-theme-set', [['dark', 'settings.dark'], ['light', 'settings.light']]),
      el('div', { class: 'setting-row' },
        el('b', { id: 'label-accent', i18n: 'settings.accent' }),
        el('div', { class: 'accent-choice' },
          el('div', { class: 'swatches', role: 'group', 'aria-labelledby': 'label-accent' }, ...ACCENTS.map(([value, name]) => el('button', { type: 'button', class: 'swatch', 'data-accent': value, 'data-color-name': name }))),
          el('label', { class: 'chip' }, el('i', {}), el('span', { i18n: 'settings.customAccent' }), el('input', { type: 'color', class: 'color-input', 'data-token': '--accent' })))),
      el('div', { class: 'setting-row' }, el('b', { i18n: 'settings.motion' }), motion),
      el('div', { class: 'setting-row' }, el('b', { i18n: 'settings.analysisNotice' }), analysisNotice),
      segmented('settings.language', 'data-lang-set', [['fr', null, 'Français'], ['en', null, 'English']])),
    el('section', { class: 'card' },
      el('h2', { i18n: 'settings.dates' }),
      el('p', { class: 'meta', i18n: 'settings.datesHelp' }),
      el('div', { class: 'setting-row' }, el('b', { i18n: 'settings.dateFromName' }), dateFromName),
      segmented('settings.datePriority', 'data-priority-set', [['embedded', 'settings.priorityEmbedded'], ['filename', 'settings.priorityFilename']])),
    el('section', { class: 'card' },
      el('h2', { i18n: 'settings.startup' }),
      choice('settings.startupOn', 'settings.startupHelp', startup),
      el('p', { class: 'meta', id: 'startup-blocked', hidden: true, i18n: 'settings.startupBlocked' }),
      choice('settings.startMinimized', 'settings.startMinimizedHelp', startMinimized),
      choice('settings.keepRunning', 'settings.keepRunningHelp', keepRunning)),
    el('section', { class: 'card' },
      el('h2', { i18n: 'settings.defaultApp' }),
      el('p', { class: 'meta', i18n: 'settings.defaultAppHelp' }),
      el('div', { id: 'formats' }),
      el('div', { class: 'actions' }, el('button', { type: 'button', class: 'btn', id: 'default-apps', i18n: 'settings.defaultAppOpen', onclick: () => actions.call('open_default_apps') }))),
    el('section', { class: 'card' },
      el('h2', { i18n: 'settings.locations' }),
      el('p', { class: 'meta', i18n: 'settings.locationsHelp' }),
      roots,
      el('div', { class: 'actions' }, el('button', { type: 'button', class: 'btn', id: 'add-root', i18n: 'settings.addFolder', onclick: () => actions.run('add_root') }))),
    el('section', { class: 'card' },
      el('h2', { i18n: 'settings.exclusions' }),
      el('p', { class: 'meta', i18n: 'settings.exclusionsHelp' }),
      exclusions,
      el('div', { class: 'actions' }, el('button', { type: 'button', class: 'btn', i18n: 'settings.excludeFolder', onclick: () => actions.run('add_folder_exclusion') })),
      patternForm('name', 'settings.excludeName'),
      patternForm('extension', 'settings.excludeExtension')),
    el('section', { class: 'card' },
      el('h2', { i18n: 'settings.aboutTitle' }),
      el('p', { class: 'meta', id: 'about' }),
      el('div', { class: 'actions' }, el('button', { type: 'button', class: 'btn', id: 'license', i18n: 'settings.license', onclick: () => showLicense(actions) }))),
  );
  // Windows a pu changer d’avis pendant que l’on était dans ses réglages.
  addEventListener('focus', () => { if (!host.hidden) showIntegration(actions); });
  return { motion, dateFromName, analysisNotice, startup, startMinimized, keepRunning };
}

export function fillSettings(state, actions) {
  const fromName = document.getElementById('date-from-name');
  fromName.setAttribute('aria-label', t('settings.dateFromName'));
  fromName.setAttribute('aria-checked', String(state.settings.dateFromName));
  fromName.classList.toggle('is-active', state.settings.dateFromName);
  document.querySelectorAll('[data-priority-set]').forEach((button) => button.classList.toggle('is-active', button.dataset.prioritySet === state.settings.datePriority));
  const notice = document.getElementById('analysis-notice');
  notice.setAttribute('aria-label', t('settings.analysisNotice'));
  notice.setAttribute('aria-checked', String(state.settings.analysisNotice));
  notice.classList.toggle('is-active', state.settings.analysisNotice);
  document.getElementById('motion').setAttribute('aria-label', t('settings.motion'));
  document.getElementById('motion').setAttribute('aria-checked', String(!state.settings.reducedMotion));
  document.getElementById('motion').classList.toggle('is-active', !state.settings.reducedMotion);
  document.querySelectorAll('.swatch').forEach((swatch) => {
    const name = t(`accent.${swatch.dataset.colorName}`);
    swatch.setAttribute('aria-label', name);
    swatch.dataset.tip = name;
  });
  set('start-minimized', 'settings.startMinimized', state.settings.startMinimized);
  set('keep-running', 'settings.keepRunning', state.settings.keepRunning);
  showIntegration(actions);
  document.getElementById('about').textContent = t('settings.about', { version: state.version });

  document.getElementById('roots').replaceChildren(...state.roots.map((root) => {
    const toggle = switchButton({
      'aria-label': t('settings.enable', { name: root.display }),
      onclick: () => actions.run('set_root_enabled', { id: root.id, enabled: !root.enabled }),
    });
    toggle.setAttribute('aria-checked', String(root.enabled));
    toggle.classList.toggle('is-active', root.enabled);
    const remove = root.origin === 'custom' && el('button', {
      type: 'button',
      class: 'btn ghost icon-only',
      'data-tip': t('action.remove'),
      'aria-label': named(t('action.remove'), root.display),
      onclick: () => actions.confirmRemoval(root),
    }, icon('trash'));
    return el('li', {}, icon('folder'), rootText(root), rootStatus(root), toggle, remove);
  }));

  const list = state.exclusions.map((exclusion) => el('li', {},
    el('span', { class: 'grow' }, exclusion.value, el('small', {}, [t(`kind.${exclusion.kind}`), exclusion.note && t(`note.${exclusion.note}`)].filter(Boolean).join(' · '))),
    el('button', {
      type: 'button',
      class: 'btn ghost icon-only',
      'data-tip': t('action.remove'),
      'aria-label': named(t('action.remove'), exclusion.value),
      onclick: () => actions.run('remove_exclusion', { id: exclusion.id }),
    }, icon('trash'))));
  document.getElementById('exclusions').replaceChildren(...(list.length ? list : [el('li', { class: 'meta' }, t('settings.noExclusion'))]));
}
