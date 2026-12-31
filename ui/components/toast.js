// Petite notification avec un son bref, produit ici : aucun fichier à livrer.
import { el, icon } from './dom.js';

const SHOWN_MS = 6000;
// Deux notes, en hertz.
const NOTES = [660, 880];

function chime() {
  try {
    const audio = new AudioContext();
    NOTES.forEach((pitch, i) => {
      const [note, volume] = [audio.createOscillator(), audio.createGain()];
      const start = audio.currentTime + i * 0.14;
      note.frequency.value = pitch;
      volume.gain.setValueAtTime(0, start);
      volume.gain.linearRampToValueAtTime(0.08, start + 0.02);
      volume.gain.exponentialRampToValueAtTime(0.0001, start + 0.45);
      note.connect(volume).connect(audio.destination);
      note.start(start);
      note.stop(start + 0.5);
    });
    setTimeout(() => audio.close(), 1500);
  } catch (error) {
    // Sans sortie audio, la notification reste visible.
  }
}

export function toast(title, text) {
  const node = el('button', { type: 'button', class: 'toast', onclick: () => leave() },
    icon('check'), el('span', {}, el('b', {}, title), el('span', { class: 'meta' }, text)));
  const leave = () => {
    const out = node.isConnected && window.DS.animate(node, [{}, { opacity: 0, transform: 'translateY(-10px)' }], 180, { fill: 'forwards' });
    if (out) out.onfinish = () => node.remove(); else node.remove();
  };
  document.getElementById('toasts').replaceChildren(node);
  window.DS.animate(node, [{ opacity: 0, transform: 'translateY(-14px)' }, {}], 260);
  setTimeout(leave, SHOWN_MS);
  chime();
}
