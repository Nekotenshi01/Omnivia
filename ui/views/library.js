// Images, Vidéos, Musique : un module par média, développable séparément.
import { el } from '../components/dom.js';
import { unavailable } from '../components/states.js';
import { t } from '../i18n.js';

const library = (id, iconName) => ({
  id,
  icon: iconName,
  render: ({ navigate }) => [unavailable(
    iconName,
    t('library.unavailable'),
    el('button', { type: 'button', class: 'btn', onclick: () => navigate('settings') }, t('action.openSettings')),
  )],
});

export const images = library('images', 'image');
export const videos = library('videos', 'video');
export const music = library('music', 'music');
