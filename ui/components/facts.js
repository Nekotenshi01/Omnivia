// Ce qu’Omnivia sait d’un fichier, en étiquettes et valeurs.
import { el } from './dom.js';
import { mediaDate, size } from './format.js';
import { clock } from './player.js';
import { t } from '../i18n.js';

const KINDS = { image: 'info.image', video: 'info.video', audio: 'info.audio' };
// Étiquettes EXIF et audio montrées telles que le fichier les donne.
const TAGS = [
  ['info.lens', ['LensModel']], ['info.aperture', ['FNumber']], ['info.exposure', ['ExposureTime']],
  ['info.iso', ['PhotographicSensitivity']], ['info.focal', ['FocalLength']], ['info.flash', ['Flash']],
  ['info.software', ['Software']],
  ['info.album', ['AlbumTitle']], ['info.genre', ['Genre']], ['info.track', ['TrackNumber']],
];

export function facts({ detail, file }) {
  const current = detail.locations.find((l) => l.id === detail.id) ?? detail.locations[0];
  const path = current?.path ?? '';
  const cut = Math.max(path.lastIndexOf('\\'), path.lastIndexOf('/'));
  const tag = (names) => file.tags.find((one) => names.includes(one.name))?.value;
  const { dates, annotation } = detail;
  const camera = [tag(['Make']), tag(['Model'])].filter(Boolean);
  const pixels = detail.width && detail.height ? (detail.width * detail.height) / 1e6 : 0;
  const extension = detail.name.includes('.') ? detail.name.split('.').pop().toUpperCase() : '';
  return [
    ['field.name', detail.name],
    ['info.type', [t(KINDS[detail.media]), extension].filter(Boolean).join(' · ')],
    ['field.title', annotation.title ?? file.fields.title],
    ['field.author', annotation.author ?? file.fields.author],
    ['info.dimensions', detail.width && `${detail.width} × ${detail.height}`],
    ['info.definition', pixels >= 0.1 && t('info.megapixels', { count: Number(pixels.toFixed(1)) })],
    ['info.duration', detail.duration_ms && clock(detail.duration_ms / 1000)],
    ['info.size', size(detail.size)],
    ['field.date', `${mediaDate(dates.used)} (${t(`source.${dates.source}`)})`],
    ['info.modified', mediaDate(dates.modified)],
    ['info.created', mediaDate(dates.created)],
    // Le modèle répète souvent la marque.
    ['info.camera', camera[1]?.startsWith(camera[0]) ? camera[1] : camera.join(' ')],
    ...TAGS.map(([label, names]) => [label, tag(names)]),
    ['info.place', file.tags.some((one) => one.name === 'GPSLatitude') && t('info.placeSaved')],
    ['field.description', annotation.description ?? file.fields.description],
    ['info.copies', detail.locations.length > 1 && t('library.copies', { count: detail.locations.length })],
    ['info.folder', path.slice(0, cut)],
  ].filter(([, value]) => value);
}

export const factList = (info) => el('dl', { class: 'facts' }, ...facts(info).flatMap(([label, value]) => [el('dt', {}, t(label)), el('dd', {}, value)]));
