// Déplacer, supprimer et partager : les mêmes boîtes pour un fichier ou plusieurs.
import { faultText } from './faults.js';
import { el, icon } from './dom.js';
import { size } from './format.js';
import { banner } from './states.js';
import { closeDialog, dialogButton as button, openDialog } from './dialog.js';
import { named, t } from '../i18n.js';

/** Compte rendu d’une action sur plusieurs fichiers. */
function report(context, result, doneKey) {
  const failures = result.failed.map((f) => named(f.name, faultText(f.code)));
  if (failures.length) context.actions.warn([result.done ? t(doneKey, { count: result.done }) : '', ...failures].filter(Boolean).join(' '));
  else context.actions.notify(t(doneKey, { count: result.done }));
}

const withSuffix = (name) => name.replace(/(\.[^.]*)?$/, ' 2$1');

export async function moveDialog(context, ids, name, done) {
  const folders = await context.actions.call('get_folders');
  if (!folders || !context.isCurrent()) return;
  let target = null;
  const conflict = el('div', { class: 'stack' });
  const newName = el('input', { type: 'text', id: 'move-name', maxLength: 255 });
  let renaming = false;
  const confirm = button(t('files.move'), () => run(), 'primary', 'move-confirm');
  confirm.disabled = true;
  const list = el('ul', { class: 'folders', id: 'folders' }, ...folders.map((folder) => {
    const choice = el('button', { type: 'button', class: 'pick', 'data-name': folder.name, 'aria-pressed': 'false' }, icon('folder'), el('span', {}, folder.name));
    choice.style.paddingInlineStart = `calc(var(--space-10) + var(--space-24) * ${folder.depth})`;
    choice.addEventListener('click', () => {
      target = folder;
      list.querySelectorAll('.pick').forEach((other) => other.setAttribute('aria-pressed', String(other === choice)));
      confirm.disabled = false;
      renaming = false;
      conflict.replaceChildren();
    });
    return el('li', {}, choice);
  }));

  async function run() {
    let result;
    try {
      result = await context.invoke('move_files', { ids, folder: target.id, name: renaming ? newName.value.trim() : null });
    } catch (code) {
      conflict.replaceChildren(banner('warning', faultText(code)));
      return;
    }
    // Un seul fichier : un conflit de nom se règle ici.
    if (ids.length === 1 && result.failed[0]?.code === 'name_taken') {
      if (!renaming) newName.value = withSuffix(name);
      renaming = true;
      conflict.replaceChildren(
        banner('warning', t('files.conflict', { folder: target.name })),
        el('label', { class: 'field' }, el('span', {}, t('files.newName')), newName));
      newName.focus();
      return;
    }
    closeDialog();
    // La vue se recharge d’abord : le compte rendu doit rester affiché.
    await done(result);
    report(context, result, 'files.moved');
  }

  openDialog(ids.length === 1 ? t('files.moveOne', { name }) : t('files.moveMany', { count: ids.length }),
    el('p', { class: 'meta' }, t('files.moveHelp')),
    list,
    conflict,
    el('div', { class: 'modal-actions' }, button(t('action.cancel'), closeDialog, 'ghost'), confirm));
}

/** `done(résultat, gardé)` : `gardé` est vrai si le fichier a seulement changé de dossier. */
export function deleteDialog(context, ids, { name, rootPath, atRoot }, done) {
  const run = async (command, doneKey) => {
    closeDialog();
    const result = await context.actions.call(command, { ids });
    if (!result) return;
    if (command !== 'remove_from_album') ids.filter((id) => !result.failed.some((f) => f.id === id)).forEach(context.forget);
    // L’exclusion créée doit figurer dans les paramètres.
    if (command === 'hide_files') await context.refreshState();
    await done(result, command === 'remove_from_album');
    report(context, result, doneKey);
  };
  const choice = (title, text, action) => el('div', { class: 'group' }, el('b', {}, title), el('p', { class: 'meta' }, text), action);
  const remove = button(t('files.removeFromAlbum'), () => run('remove_from_album', 'files.moved'), '', 'remove-from-album');
  remove.disabled = !!atRoot;
  openDialog(ids.length === 1 ? t('files.deleteOne', { name }) : t('files.deleteMany', { count: ids.length }),
    choice(t('files.hide'), t('files.hideHelp'), button(t('files.hide'), () => run('hide_files', 'files.hidden'), '', 'hide-file')),
    choice(t('files.deleteFile'), t('files.deleteHelp'), button(t('media.trash'), () => run('trash_files', 'files.trashed'), 'danger', 'trash-file')),
    choice(t('files.removeFromAlbum'), atRoot ? t('files.atRoot') : rootPath ? t('files.removeTo', { path: rootPath }) : t('files.removeHelp'), remove),
    el('div', { class: 'modal-actions' }, button(t('action.cancel'), closeDialog, 'ghost')));
}

const TARGETS = [
  ['localsend', 'share.localsend', 'share.localsendHelp', 'primary'],
  ['gmail', 'share.gmail', 'share.gmailHelp', ''],
  ['windows', 'share.windows', 'share.windowsHelp', ''],
];

export async function shareDialog(context, ids) {
  const info = await context.actions.call('share_info', { ids });
  if (!info || !context.isCurrent()) return;
  const status = el('div', { id: 'share-status', 'aria-live': 'polite' });
  const choices = TARGETS.map(([target, title, help, kind]) => {
    const missing = target === 'localsend' && !info.localsend;
    const open = button(t(`share.open.${target}`), async () => {
      try {
        await context.invoke('share_files', { ids, target });
      } catch (code) {
        status.replaceChildren(banner('warning', faultText(code)));
        return;
      }
      status.replaceChildren(banner('success', t(`share.handed.${target}`)));
    }, kind, `share-${target}`);
    open.disabled = missing;
    return el('div', { class: 'group' }, el('b', {}, t(title)), el('p', { class: 'meta' }, t(missing ? 'error.no_localsend' : help)), open);
  });
  openDialog(t('share.title', { count: info.names.length }),
    el('p', { class: 'meta' }, `${info.names.slice(0, 5).join(', ')}${info.names.length > 5 ? '…' : ''} · ${size(info.size)}`),
    info.located ? banner('warning', t('share.located')) : null,
    ...choices,
    status,
    el('p', { class: 'meta' }, t('share.disclaimer')),
    el('div', { class: 'modal-actions' }, button(t('action.close'), closeDialog, 'ghost')));
}
