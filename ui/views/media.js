// Fiche d’un média. « Dans Omnivia » (base) et « dans le fichier » restent distincts.
import { el, icon } from '../components/dom.js';
import { artworkItems } from '../components/actions.js';
import { factList } from '../components/facts.js';
import { clock } from '../components/player.js';
import { favoriteButton } from '../components/favorite.js';
import { mediaDate, size } from '../components/format.js';
import { banner, empty, loading } from '../components/states.js';
import { ICONS, picture } from '../components/tiles.js';
import { named, t } from '../i18n.js';
import { confirmEverywhere, confirmLocation } from './trash.js';
import { once } from '../components/dialog.js';
import { deleteDialog, moveDialog, shareDialog } from '../components/files.js';

const FIELDS = ['title', 'author', 'description', 'comment', 'date'];
const GROUPS = ['exif', 'iptc', 'xmp', 'audio'];

let host = null;

async function load(context) {
  const target = host;
  const info = await context.actions.call('get_media', { id: context.detail.id });
  if (target !== host) return;
  if (!info) { target.replaceChildren(empty('file', t('error.not_found'))); return; }
  // La date et l’emplacement complètent le nom ; le titre de page reste court.
  context.header({ subtitle: info.detail.name });
  // La visionneuse d’où l’on vient suit un renommage ou une écriture.
  context.updateItem(info.detail.id, { name: info.detail.name, modified: info.detail.modified });
  target.replaceChildren(...content(context, info));
}

const card = (title, ...children) => el('section', { class: 'card' }, el('h2', {}, title), ...children);

function content(context, { detail, favorite, file, file_error: fileError, at_root: atRoot, root_path: rootPath }) {
  const { actions } = context;
  const reload = () => load(context);
  const inputs = {};
  const rows = FIELDS.map((field) => {
    const long = field === 'description' || field === 'comment';
    const input = el(long ? 'textarea' : 'input', { id: `field-${field}`, maxLength: 4000 });
    if (!long) input.type = 'text';
    input.value = detail.annotation[field] ?? '';
    // La date retenue remplit le champ : on la corrige au lieu de la retaper.
    if (field === 'date') input.value ||= detail.dates.used ?? '';
    if (field === 'date') input.placeholder = t('media.dateFormat');
    input.disabled = !detail.analyzed;
    inputs[field] = input;
    const inFile = file.fields[field];
    return el('label', { class: 'field' },
      el('span', {}, t(`field.${field}`)),
      input,
      el('small', { class: 'meta', 'data-in-file': field }, inFile
        ? t('media.inFile', { value: field === 'date' ? mediaDate(inFile) : inFile })
        : t('media.notInFile')),
      // La date retenue se voit là où on la cherche, sans remplir le champ à la place de l’utilisateur.
      field === 'date' && el('small', { class: 'meta', id: 'date-used' }, t('media.dateUsed', {
        date: mediaDate(detail.dates.used), source: t(`source.${detail.dates.source}`),
      })));
  });
  const shown = inputs.date.value;
  let proposed = false;
  const dateChosen = () => proposed || inputs.date.value.trim() !== shown;
  /** Une date seulement montrée n’est pas une saisie : elle garde son origine. */
  const values = () => ({
    ...Object.fromEntries(FIELDS.map((field) => [field, inputs[field].value.trim() || null])),
    ...(dateChosen() ? {} : { date: detail.annotation.date ?? null }),
  });

  const save = async () => {
    if (await actions.call('save_annotation', { id: detail.id, annotation: values() }) === undefined) return;
    await reload();
    actions.notify(t('media.saved'));
  };

  const writeToFile = () => {
    const changes = {};
    const wanted = values();
    // La date lue dans le nom manque au fichier : on propose de l’y écrire.
    if (!dateChosen() && detail.dates.source === 'filename') wanted.date = shown;
    for (const [field, value] of Object.entries(wanted)) {
      if (value && value !== file.fields[field] && file.writable.includes(field)) changes[field] = value;
    }
    const names = Object.keys(changes);
    if (!names.length) { actions.notify(t('media.nothingToWrite')); return; }
    actions.confirm({
      title: t('confirm.writeTitle'),
      text: `${t('confirm.writeText', { name: detail.name })}\n${names.map((field) => t('confirm.change', {
        field: t(`field.${field}`), before: file.fields[field] ?? t('media.empty'), after: changes[field],
      })).join('\n')}`,
      ok: t('media.write'),
      safe: true,
      run: async () => {
        const warnings = await actions.call('write_metadata', { id: detail.id, changes });
        if (warnings === undefined) return;
        await reload();
        actions.notify([t('media.written'), ...(warnings ?? []).map((w) => t(`warning.${w}`))].join(' '));
      },
    });
  };

  const { dates } = detail;
  const sources = ['user', 'embedded', 'filename', 'modified', 'created']
    .filter((source) => dates[source])
    .map((source) => el('li', {},
      el('span', { class: 'grow' }, t(`source.${source}`), el('small', {}, mediaDate(dates[source]))),
      source === dates.source && el('span', { class: 'badge is-success' }, icon('check'), t('media.used')),
      source === 'filename' && detail.analyzed && el('button', { type: 'button', class: 'btn ghost', id: 'propose-date', onclick: () => { proposed = true; inputs.date.value = dates.filename; inputs.date.focus(); } }, t('media.useNameDate'))));

  const name = el('input', { type: 'text', id: 'new-name', maxLength: 255, autocomplete: 'off' });
  name.value = detail.name;
  const rename = el('form', {
    class: 'add-row',
    onsubmit: (event) => {
      event.preventDefault();
      const next = name.value.trim();
      if (!next || next === detail.name) return;
      actions.confirm({
        title: t('confirm.renameTitle'),
        text: t('confirm.renameText', { before: detail.name, after: next }),
        ok: t('media.rename'),
        safe: true,
        run: async () => {
          if (await actions.call('rename_file', { id: detail.id, name: next }) === undefined) return;
          await reload();
          actions.notify(t('media.renamed'));
        },
      });
    },
  },
  el('label', { class: 'field' }, el('span', {}, t('field.name')), name),
  el('button', { type: 'submit', class: 'btn' }, t('media.rename')));

  const current = detail.locations.find((l) => l.id === detail.id);
  const gone = (id) => () => { if (context.isCurrent()) return id === detail.id ? context.dropItem(id) : reload(); return null; };
  const locationRow = (location, removable) => el('li', {},
    icon('folder'),
    el('span', { class: 'grow' }, location.path,
      location.same_physical_file && el('small', {}, t('media.samePhysical'))),
    removable && el('button', { type: 'button', class: 'btn ghost icon-only', 'data-tip': t('media.trash'), 'aria-label': named(t('media.trash'), location.path), onclick: () => confirmLocation(context, location, gone(location.id)) }, icon('trash')));

  const summary = [
    size(detail.size),
    detail.width && detail.height && `${detail.width} × ${detail.height}`,
    detail.duration_ms && clock(detail.duration_ms / 1000),
    current?.path,
  ].filter(Boolean).join(' · ');

  // Retouche, partage, impression et gestion du fichier.
  const action = (id, iconName, label, onclick, kind = '') => el('button', { type: 'button', class: `btn ${kind}`.trim(), id, onclick: once(async () => onclick()) }, icon(iconName), label);
  const image = detail.media === 'image';
  const toolbar = el('div', { class: 'actions', id: 'file-actions' },
    favoriteButton(context, detail.id, favorite),
    image && action('edit', 'edit', t('files.edit'), () => context.openTool('edit', detail.id, detail.modified), 'primary'),
    action('share', 'share', t('files.share'), () => shareDialog(context, [detail.id])),
    image && action('print', 'print', t('files.print'), () => context.openTool('print', detail.id, detail.modified)),
    action('move', 'folder', t('files.move'), () => moveDialog(context, [detail.id], detail.name, (result) => (result.done ? reload() : null))),
    action('delete', 'trash', t('files.delete'), () => deleteDialog(context, [detail.id], { name: detail.name, atRoot, rootPath }, async (result) => {
      if (!result.done) return;
      // Retiré de l’album : la fiche reste ; à la Corbeille : on la quitte.
      try { await context.invoke('get_media', { id: detail.id }); await reload(); } catch (code) { if (context.isCurrent()) context.dropItem(detail.id); }
    })));

  const [preview, ...cards] = [
    el('section', { class: 'preview' },
      picture(context, detail.id, detail.modified, ICONS[detail.media], 1024),
      el('div', {}, el('h2', {}, detail.name), el('p', { class: 'meta' }, summary)),
      toolbar,
      detail.media === 'audio' && el('div', { class: 'actions' }, el('button', {
        type: 'button',
        class: 'btn primary',
        id: 'play-track',
        onclick: async () => {
          const next = await context.actions.call('play_songs', { ids: [detail.id], start: 0, shuffle: null });
          if (next) context.player.apply(next);
        },
      }, t('viewer.play'))),
      detail.media !== 'image' && detail.analyzed && el('div', { class: 'actions' }, ...artworkItems(context, detail.id, reload).map((one) => action(one.id, one.icon, one.label, one.run))),
      context.detail.album && detail.media === 'image' && el('div', { class: 'actions' }, el('button', {
        type: 'button',
        class: 'btn',
        id: 'set-cover',
        onclick: async () => {
          if (await actions.call('set_cover', { folder: context.detail.album.id, file: detail.id }) !== undefined) actions.notify(t('media.coverSet'));
        },
      }, t('media.setCover', { name: context.detail.album.name })))),
    card(t('media.details'), factList({ detail, file })),
    card(t('media.information'),
      el('p', { class: 'meta' }, t('media.informationHelp')),
      !detail.analyzed && banner('warning', t('error.not_analyzed')),
      fileError && banner('warning', t(`error.${fileError}`)),
      ...rows,
      el('div', { class: 'actions' },
        el('button', { type: 'button', class: 'btn primary', id: 'save', disabled: !detail.analyzed, onclick: save }, t('media.save')),
        el('button', { type: 'button', class: 'btn', id: 'write', disabled: !file.writable.length, onclick: writeToFile }, t('media.write'))),
      !file.writable.length && el('p', { class: 'meta' }, t('media.readOnly'))),
    card(t('media.dates'), el('ul', { class: 'list', id: 'dates' }, ...sources)),
    card(t('field.name'), rename),
    card(t('media.locations', { count: detail.locations.length }),
      el('p', { class: 'meta' }, t(detail.locations.length > 1 ? 'media.sameContent' : 'media.singleCopy')),
      el('ul', { class: 'list', id: 'locations' }, ...detail.locations.map((l) => locationRow(l, detail.locations.length > 1))),
      el('div', { class: 'actions' }, el('button', { type: 'button', class: 'btn danger', id: 'trash-all', onclick: () => confirmEverywhere(context, detail.id, detail.locations, () => { if (context.isCurrent()) context.dropItem(detail.id); }) }, t('media.trashAll'))),
      detail.homonyms.length > 0 && el('h3', {}, t('media.homonyms')),
      detail.homonyms.length > 0 && el('ul', { class: 'list' }, ...detail.homonyms.map((l) => locationRow(l, false)))),
    card(t('media.fileMetadata'),
      file.tags.length
        ? el('div', {}, ...GROUPS.filter((group) => file.tags.some((tag) => tag.group === group)).map((group) => el('details', { 'data-group': group },
          el('summary', {}, icon('right'), t(`group.${group}`)),
          el('ul', { class: 'list' }, ...file.tags.filter((tag) => tag.group === group).map((tag) => el('li', {},
            el('span', { class: 'grow' }, tag.name, el('small', {}, tag.value))))))))
        : el('p', { class: 'meta' }, t('media.noMetadata'))),
  ];
  return [el('div', { class: 'sheet-columns' }, preview, el('div', { class: 'stack' }, ...cards))];
}

export default {
  render: (context) => {
    context.header({ title: t('media.sheet'), subtitle: '' });
    host = el('div', { class: 'stack' }, loading());
    load(context);
    return [host];
  },
};
