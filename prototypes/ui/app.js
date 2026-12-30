(() => {
  'use strict';
  const { invoke, convertFileSrc } = window.__TAURI__.core;
  const $ = (id) => document.getElementById(id);
  const IMAGES = ['jpg', 'jpeg', 'png', 'gif', 'bmp', 'webp', 'avif', 'heic', 'tif', 'tiff'];
  const VIDEOS = ['mp4', 'm4v', 'mov', 'mkv', 'webm', 'avi', 'wmv', 'mpg', 'mpeg'];
  const CODECS = {
    'MP4 H.264': 'video/mp4; codecs="avc1.64001f"',
    'MP4 H.265 (HEVC)': 'video/mp4; codecs="hvc1.1.6.L93.B0"',
    'MP4 AV1': 'video/mp4; codecs="av01.0.04M.08"',
    'WebM VP9': 'video/webm; codecs="vp9"',
    'MKV': 'video/x-matroska',
    'AVI': 'video/x-msvideo',
    'WMV': 'video/x-ms-wmv',
    'MOV': 'video/quicktime',
  };

  const say = (text) => {
    $('message').textContent = text;
    $('message').hidden = !text;
  };

  const run = async (command) => {
    say('');
    try {
      return await invoke(command);
    } catch (error) {
      say(String(error));
      return undefined;
    }
  };

  const verdict = (text) => { $('verdict').textContent = text; };

  const preview = (file) => {
    const box = $('preview');
    box.replaceChildren();
    const extension = file.name.split('.').pop().toLowerCase();
    const windows = file.thumbnail ? 'miniature Windows : oui' : 'miniature Windows : non';
    const isImage = IMAGES.includes(extension);
    if (!isImage && !VIDEOS.includes(extension)) {
      verdict(`Ni image ni vidéo reconnue, ${windows}.`);
      return;
    }
    const media = document.createElement(isImage ? 'img' : 'video');
    const done = (ok) => verdict(`Aperçu dans la fenêtre : ${ok ? 'oui' : 'non'}, ${windows}.`);
    media.addEventListener(isImage ? 'load' : 'loadedmetadata', () => {
      // Une vidéo sans image décodable annonce une largeur nulle (son seul).
      done(isImage || media.videoWidth > 0);
    });
    media.addEventListener('error', () => { media.remove(); done(false); });
    if (isImage) media.alt = file.name;
    else media.controls = true;
    media.src = convertFileSrc(file.path);
    box.append(media);
  };

  const confirmRecycle = (asking) => {
    $('recycle').hidden = asking;
    $('confirm').hidden = !asking;
    $('cancel').hidden = !asking;
  };

  $('choose').addEventListener('click', async () => {
    const file = await run('choose_file');
    if (!file) return;
    confirmRecycle(false);
    $('selected').textContent = file.path;
    preview(file);
  });
  $('play').addEventListener('click', () => run('audio_play'));
  $('toggle').addEventListener('click', () => run('audio_toggle'));
  $('share').addEventListener('click', () => run('share_selected'));
  $('print').addEventListener('click', () => run('print_selected'));
  $('recycle').addEventListener('click', () => confirmRecycle(true));
  $('cancel').addEventListener('click', () => confirmRecycle(false));
  $('confirm').addEventListener('click', async () => {
    confirmRecycle(false);
    $('preview').replaceChildren();
    const result = await run('recycle_selected');
    if (result === null) {
      $('selected').textContent = 'Fichier envoyé à la Corbeille.';
      verdict('Aucun fichier à tester.');
    }
  });
  confirmRecycle(false);

  setInterval(async () => {
    const audio = await invoke('audio_status').catch(() => null);
    if (!audio) return;
    $('audio').textContent = audio.playing
      ? `Lecture : ${Math.floor(audio.position)} s.`
      : 'À l’arrêt.';
  }, 1000);

  invoke('selftest_requested').then((requested) => {
    if (!requested) return;
    const probe = document.createElement('video');
    const formats = Object.fromEntries(
      Object.entries(CODECS).map(([name, type]) => [name, probe.canPlayType(type) || 'non']),
    );
    invoke('selftest_report', { formats });
  });
})();
