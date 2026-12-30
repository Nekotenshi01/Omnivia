// Images, Vidéos, Musique : un module par média, développable séparément.
import { el } from '../components/dom.js';
import { unavailable } from '../components/states.js';
import { t } from '../i18n.js';

const library = (id, iconName, counter) => ({
  id,
  icon: iconName,
  render: ({ index, navigate }) => [unavailable(
    iconName,
    t('library.unavailable', { count: index?.summary[counter] ?? 0 }),
    el('button', { type: 'button', class: 'btn', onclick: () => navigate('albums') }, t('action.openAlbums')),
  )],
});

export const images = library('images', 'image', 'images');
export const videos = library('videos', 'video', 'videos');
export const music = library('music', 'music', 'audios');
