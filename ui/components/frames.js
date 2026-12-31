// Image tirée d’une vidéo que Windows ne sait pas illustrer. Elle rejoint le cache des
// vignettes : le travail n’est fait qu’une fois, et la vidéo n’est pas modifiée.
const PATIENCE_MS = 8000;
const SIDE = 1024;
/** Moments essayés, en part de la durée : un film s’ouvre souvent sur du noir. */
const MOMENTS = [0.1, 0.3, 0.55];
const DARK = 18;
const asked = new Map();
let last = Promise.resolve();

const once = (video, name) => new Promise((done, fail) => {
  const limit = setTimeout(() => fail(new Error('délai')), PATIENCE_MS);
  const end = (action) => () => { clearTimeout(limit); action(); };
  video.addEventListener(name, end(done), { once: true });
  video.addEventListener('error', end(() => fail(new Error('illisible'))), { once: true });
});

function light(canvas) {
  const small = document.createElement('canvas');
  small.width = 16;
  small.height = 16;
  const brush = small.getContext('2d', { willReadFrequently: true });
  brush.drawImage(canvas, 0, 0, 16, 16);
  const { data } = brush.getImageData(0, 0, 16, 16);
  return data.reduce((sum, value, i) => (i % 4 === 3 ? sum : sum + value), 0) / (16 * 16 * 3);
}

async function make(context, id, version) {
  const video = document.createElement('video');
  // Sans cette demande, la page n’aurait pas le droit de relire l’image dessinée.
  video.crossOrigin = 'anonymous';
  video.muted = true;
  video.preload = 'auto';
  try {
    const ready = once(video, 'loadeddata');
    video.src = context.source(id, version);
    await ready;
    if (!video.videoWidth) return false;
    const scale = Math.min(1, SIDE / Math.max(video.videoWidth, video.videoHeight));
    const canvas = document.createElement('canvas');
    canvas.width = Math.max(1, Math.round(video.videoWidth * scale));
    canvas.height = Math.max(1, Math.round(video.videoHeight * scale));
    const brush = canvas.getContext('2d');
    for (const part of Number.isFinite(video.duration) ? MOMENTS : [0]) {
      if (part) {
        const there = once(video, 'seeked');
        video.currentTime = video.duration * part;
        await there;
      }
      brush.drawImage(video, 0, 0, canvas.width, canvas.height);
      if (light(canvas) > DARK) break;
    }
    const blob = await new Promise((done) => canvas.toBlob(done, 'image/jpeg', 0.85));
    await context.invoke('save_frame', { id, image: [...new Uint8Array(await blob.arrayBuffer())] });
    return true;
  } catch (problem) {
    return false;
  } finally {
    video.removeAttribute('src');
    video.load();
  }
}

/** Vrai quand la vignette existe désormais. Une vidéo à la fois, une seule tentative par séance. */
export function makeFrame(context, id, version) {
  // Un fichier reçu de Windows n’a pas de place dans le cache.
  if (id < 0) return Promise.resolve(false);
  const key = `${id}-${version}`;
  if (!asked.has(key)) {
    last = last.then(() => make(context, id, version));
    asked.set(key, last);
  }
  return asked.get(key);
}

/** L’adresse change : la vignette absente ne doit pas être reprise du cache de la page. */
export const framed = (version) => `${version}1`;
