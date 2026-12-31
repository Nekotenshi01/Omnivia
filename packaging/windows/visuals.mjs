// Images et couleurs de l’installateur, lues dans l’interface rendue (INS-06).
// Aucune couleur n’est écrite ici : tout vient de `ui/tokens.css` et `ui/app.css`.
//
//   node packaging/windows/visuals.mjs DOSSIER          produit les fichiers
//   node packaging/windows/visuals.mjs --icons          met à jour app/icons
//   node packaging/windows/visuals.mjs --check          compare app/icons au rendu courant
import { execFileSync } from 'node:child_process';
import { existsSync, mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { dirname, join, resolve } from 'node:path';
import { fileURLToPath, pathToFileURL } from 'node:url';
import { crc32, deflateSync, inflateSync } from 'node:zlib';

const root = resolve(dirname(fileURLToPath(import.meta.url)), '../..');
const styles = ['fonts.css', 'tokens.css', 'components.css', 'app.css'].map(name => pathToFileURL(join(root, 'ui', name)).href);
const icons = join(root, 'app/icons');
const ICON_SIZES = [16, 20, 24, 32, 40, 48, 64, 256];

// Couleurs reprises par l’installateur : constante de l’assistant, jeton de l’interface.
const COLORS = {
  Window: '--surface-window', Pane: '--surface-pane', TextPrimary: '--text-primary',
  TextSecondary: '--text-secondary', Accent: '--accent',
};

const browser = [
  process.env.OMNIVIA_BROWSER,
  ...[process.env['ProgramFiles(x86)'], process.env.ProgramFiles].filter(Boolean).flatMap(base => [
    join(base, 'Microsoft/Edge/Application/msedge.exe'), join(base, 'Google/Chrome/Application/chrome.exe'),
  ]),
].find(path => path && existsSync(path));
if (!browser) throw new Error('Edge ou Chrome est nécessaire (ou OMNIVIA_BROWSER).');

const work = mkdtempSync(join(tmpdir(), 'omnivia-visuels-'));

function render(body, args) {
  const page = join(work, 'page.html');
  writeFileSync(page, `<!doctype html><html data-theme="dark" data-surface="chalk"><meta charset="utf-8">
${styles.map(href => `<link rel="stylesheet" href="${href}">`).join('')}<style>
html,body{margin:0;height:100%;overflow:hidden;background:none}</style>${body}</html>`);
  return execFileSync(browser, ['--headless', '--disable-gpu', '--disable-lcd-text', '--no-first-run', '--hide-scrollbars',
    '--force-device-scale-factor=1', '--default-background-color=00000000', '--allow-file-access-from-files',
    '--virtual-time-budget=2000', `--user-data-dir=${join(work, 'profil')}`, ...args, pathToFileURL(page).href,
  ], { stdio: ['ignore', 'pipe', 'ignore'], timeout: 60000 });
}

function image(body, width, height) {
  const file = join(work, 'image.png');
  rmSync(file, { force: true });
  // La fenêtre sans affichage a une taille minimale : on rend plus grand, puis on découpe.
  render(`<div style="position:absolute;left:0;top:0;width:${width}px;height:${height}px">${body}</div>`,
    [`--screenshot=${file}`, `--window-size=${Math.max(width, 600)},${Math.max(height, 600)}`]);
  return crop(readFileSync(file), width, height);
}

function colors() {
  const probes = Object.entries(COLORS)
    .map(([name, token]) => `<i data-name="${name}" style="color:var(${token})"></i>`).join('');
  const html = render(`<body>${probes}<script>
document.querySelectorAll('i').forEach(node => {
  const canvas = document.createElement('canvas').getContext('2d', { willReadFrequently: true });
  canvas.fillStyle = getComputedStyle(node).color; canvas.fillRect(0, 0, 1, 1);
  const [r, g, b] = canvas.getImageData(0, 0, 1, 1).data;
  node.textContent = '#' + [r, g, b].map(v => v.toString(16).padStart(2, '0')).join('');
});</script></body>`, ['--dump-dom']).toString('utf8');
  return Object.fromEntries(Object.keys(COLORS).map(name => {
    const value = html.match(new RegExp(`data-name="${name}"[^>]*>(#[0-9a-f]{6})<`));
    if (!value) throw new Error(`Couleur illisible : ${name}`);
    return [name, value[1]];
  }));
}

// --- PNG : lecture et écriture minimales, sans dépendance -------------------------------------

function decode(png) {
  let at = 8, width, height, channels; const data = [];
  while (at < png.length) {
    const size = png.readUInt32BE(at), kind = png.toString('latin1', at + 4, at + 8), body = png.subarray(at + 8, at + 8 + size);
    if (kind === 'IHDR') { width = body.readUInt32BE(0); height = body.readUInt32BE(4); channels = { 2: 3, 6: 4 }[body[9]]; }
    if (kind === 'IDAT') data.push(body);
    at += size + 12;
  }
  if (!channels) throw new Error('PNG non géré');
  const raw = inflateSync(Buffer.concat(data)), stride = width * channels, lines = Buffer.alloc(stride * height);
  for (let y = 0; y < height; y++) {
    const filter = raw[y * (stride + 1)];
    for (let x = 0; x < stride; x++) {
      const a = x >= channels ? lines[y * stride + x - channels] : 0, b = y ? lines[(y - 1) * stride + x] : 0;
      const c = x >= channels && y ? lines[(y - 1) * stride + x - channels] : 0, p = a + b - c;
      const pa = Math.abs(p - a), pb = Math.abs(p - b), pc = Math.abs(p - c);
      const guess = [0, a, b, (a + b) >> 1, pa <= pb && pa <= pc ? a : pb <= pc ? b : c][filter];
      lines[y * stride + x] = raw[y * (stride + 1) + 1 + x] + guess;
    }
  }
  const pixels = Buffer.alloc(width * height * 4, 255);
  for (let i = 0; i < width * height; i++) lines.copy(pixels, i * 4, i * channels, (i + 1) * channels);
  return { width, height, pixels };
}

function encode({ width, height, pixels }) {
  const chunk = (kind, body) => {
    const out = Buffer.alloc(body.length + 12);
    out.writeUInt32BE(body.length, 0); out.write(kind, 4, 'latin1'); body.copy(out, 8);
    out.writeUInt32BE(crc32(out.subarray(4, body.length + 8)), body.length + 8);
    return out;
  };
  const header = Buffer.alloc(13); header.writeUInt32BE(width, 0); header.writeUInt32BE(height, 4); header[8] = 8; header[9] = 6;
  const raw = Buffer.alloc((width * 4 + 1) * height);
  for (let y = 0; y < height; y++) pixels.copy(raw, y * (width * 4 + 1) + 1, y * width * 4, (y + 1) * width * 4);
  return Buffer.concat([Buffer.from('89504e470d0a1a0a', 'hex'), chunk('IHDR', header), chunk('IDAT', deflateSync(raw, { level: 9 })), chunk('IEND', Buffer.alloc(0))]);
}

function crop(png, width, height) {
  const source = decode(png), pixels = Buffer.alloc(width * height * 4);
  for (let y = 0; y < height; y++) source.pixels.copy(pixels, y * width * 4, y * source.width * 4, (y * source.width + width) * 4);
  return encode({ width, height, pixels });
}

function ico(images) {
  const head = Buffer.alloc(6 + 16 * images.length); head.writeUInt16LE(1, 2); head.writeUInt16LE(images.length, 4);
  let offset = head.length;
  images.forEach(({ size, png }, i) => {
    const at = 6 + 16 * i; head[at] = head[at + 1] = size % 256;
    head.writeUInt16LE(1, at + 4); head.writeUInt16LE(32, at + 6);
    head.writeUInt32LE(png.length, at + 8); head.writeUInt32LE(offset, at + 12); offset += png.length;
  });
  return Buffer.concat([head, ...images.map(({ png }) => png)]);
}

// --- Dessins -----------------------------------------------------------------------------------
// La marque de l’app, telle quelle dans la page : une tuile à deux oreilles, centrée dans un carré.
const mark = readFileSync(join(root, 'ui/index.html'), 'utf8').match(/<svg class="brand-mark"[^>]*>(.*?)<\/svg>/)?.[1];
if (!mark) throw new Error('Marque introuvable dans ui/index.html');
const MARK = `<svg viewBox="-1 0 38 38" style="display:block;width:100%;height:100%">${mark}</svg>`;

const icon = size => image(MARK, size, size);

// Panneau des pages d’accueil et de fin, mesuré en unités de 1/164 de sa largeur.
const panel = (width, height) => image(`<div style="--u:${width / 164}px;height:100%;background:var(--surface-window);
display:flex;flex-direction:column;align-items:center;justify-content:center;gap:calc(14*var(--u))">
<div style="width:calc(64*var(--u));height:calc(64*var(--u))">${MARK}</div>
<div style="font-size:calc(26*var(--u));font-weight:var(--fw-title);letter-spacing:var(--ls-title);line-height:var(--lh-title);color:var(--text-primary)">Omnivia</div></div>`, width, height);

function makeIcons() {
  const images = ICON_SIZES.map(size => ({ size, png: icon(size) }));
  return { 'icon.ico': ico(images), 'icon.png': images.at(-1).png };
}

// Écart maximal toléré par composante : le lissage varie un peu d’un navigateur à l’autre.
function differs(a, b) {
  const x = decode(a), y = decode(b);
  if (x.width !== y.width || x.height !== y.height) return true;
  return x.pixels.some((value, i) => Math.abs(value - y.pixels[i]) > 24);
}

const unpack = file => Array.from({ length: file.readUInt16LE(4) }, (_, i) => {
  const at = 6 + 16 * i, offset = file.readUInt32LE(at + 12);
  return file.subarray(offset, offset + file.readUInt32LE(at + 8));
});

try {
  const [argument] = process.argv.slice(2);
  if (argument === '--icons' || argument === '--check') {
    const made = makeIcons();
    if (argument === '--icons') {
      for (const [name, data] of Object.entries(made)) writeFileSync(join(icons, name), data);
    } else {
      const now = unpack(readFileSync(join(icons, 'icon.ico'))), wanted = unpack(made['icon.ico']);
      if (now.length !== wanted.length || wanted.some((png, i) => differs(now[i], png)) || differs(readFileSync(join(icons, 'icon.png')), made['icon.png'])) {
        throw new Error('app/icons ne correspond plus au design system : lancer visuals.mjs --icons');
      }
      console.log('Icônes conformes au rendu courant.');
    }
  } else if (argument) {
    mkdirSync(argument, { recursive: true });
    for (const [width, height] of [[202, 386], [336, 643], [430, 824]]) writeFileSync(join(argument, `panel-${width}.png`), panel(width, height));
    for (const size of [58, 97, 159]) writeFileSync(join(argument, `small-${size}.png`), icon(size));
    const values = colors();
    writeFileSync(join(argument, 'colors.iss'), Object.entries(values).map(([name, value]) => `#define Color${name} "${value}"\n`).join(''));
    writeFileSync(join(argument, 'ds_colors.json'), JSON.stringify(values, null, 2) + '\n');
    console.log(JSON.stringify(values));
  } else {
    throw new Error('Usage : visuals.mjs DOSSIER | --icons | --check');
  }
} finally {
  rmSync(work, { recursive: true, force: true, maxRetries: 10, retryDelay: 200 });
}
