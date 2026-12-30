// Deux actions distinctes, toujours confirmées : un emplacement, ou tous.
import { t } from '../i18n.js';

export function confirmLocation(context, location, done) {
  context.actions.confirm({
    title: t('confirm.trashTitle'),
    text: t('confirm.trashText', { path: location.path }),
    ok: t('media.trash'),
    run: async () => { if (await context.actions.call('trash_location', { id: location.id }) !== undefined) done(); },
  });
}

export function confirmEverywhere(context, id, locations, done) {
  context.actions.confirm({
    title: t('confirm.trashAllTitle'),
    text: `${t('confirm.trashAllText', { count: locations.length })}\n${locations.map((l) => l.path).join('\n')}`,
    ok: t('media.trashAll'),
    run: async () => { if (await context.actions.call('trash_everywhere', { id, expected: locations.length }) !== undefined) done(); },
  });
}
