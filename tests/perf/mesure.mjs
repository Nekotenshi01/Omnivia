// Mesures sur une bibliothèque donnée (Linux, WebDriver). Ce ne sont pas des seuils.
// Lancement : node tests/perf/mesure.mjs <programme> <dossier> (voir README).
// <dossier> contient Images/, Videos/, Musique/, data/ et config/user-dirs.dirs.
import { spawn, execFileSync } from 'node:child_process';
import { join, resolve } from 'node:path';

const app = resolve(process.argv[2]);
const root = resolve(process.argv[3]);
const env = { ...process.env, HOME: root, XDG_CONFIG_HOME: join(root, 'config'), OMNIVIA_DATA_DIR: join(root, 'data') };
const driver = spawn('tauri-driver', [], { env, stdio: 'ignore' });
const sleep = (ms) => new Promise((done) => setTimeout(done, ms));
let session;
async function call(method, path, body) {
  const response = await fetch(`http://127.0.0.1:4444${path}`, { method, headers: { 'Content-Type': 'application/json' }, body: body && JSON.stringify(body) });
  const { value } = await response.json();
  if (!response.ok) throw new Error(JSON.stringify(value));
  return value;
}
const js = (script, ...args) => call('POST', `/session/${session}/execute/sync`, { script, args });
const until = async (script, limit = 600000) => {
  const start = Date.now();
  while (!(await js(script))) { if (Date.now() - start > limit) throw new Error(`délai : ${script}`); await sleep(50); }
  return Date.now() - start;
};
const open = async () => {
  const start = Date.now();
  ({ sessionId: session } = await call('POST', '/session', { capabilities: { alwaysMatch: { 'tauri:options': { application: app } } } }));
  await until('return document.body?.dataset.ready === "true"');
  return Date.now() - start;
};
// Mémoire résidente de l’application et de ses processus web, en Mo.
const memory = () => execFileSync('ps', ['-eo', 'rss=,args=']).toString().split('\n')
  .filter((line) => /omnivia($| )|WebKit(Web|Network)Process/.test(line) && !/mesure|tauri-driver|WebKitWebDriver/.test(line))
  .map((line) => `${line.trim().split(/\s+/)[1].split('/').pop()} ${Math.round(parseInt(line, 10) / 1024)}`).join(', ');
const cpu = () => execFileSync('ps', ['-eo', 'times=,comm=']).toString().split('\n')
  .filter((line) => /omnivia|WebKit/.test(line)).reduce((sum, line) => sum + parseInt(line, 10), 0);
const settled = 'return document.querySelector("#analysis [role=status]")?.textContent.startsWith("À jour")';
const nav = async (id, ready) => { const start = Date.now(); await js(`document.querySelector('[data-view-id="${id}"]').click()`); await until(ready); return Date.now() - start; };
const report = (name, value) => console.log(`${name} : ${value}`);

try {
  await sleep(1000);
  report('démarrage (base vide ou existante), ms', await open());
  report('analyse jusqu’à « À jour », ms', await until(settled));
  report('mémoire après analyse, Mo', memory());
  await call('DELETE', `/session/${session}`);
  await sleep(1500);
  report('redémarrage, ms', await open());
  report('nouvelle analyse sans changement, ms', await until(settled));
  report('vue Images (120 vignettes listées), ms', await nav('images', 'return !!document.querySelector("#library li")'));
  report('vue Albums, ms', await nav('albums', 'return !!document.querySelector("#view .media")'));
  for (const name of [join(root, 'Images'), 'Grandes']) {
    const start = Date.now();
    await js('document.querySelector(`[data-name="${arguments[0]}"]`).click()', name);
    await until(name === 'Grandes' ? 'return !!document.querySelector(\'[data-name="photo 000.jpg"]\')' : 'return !!document.querySelector(\'[data-name="Grandes"]\')');
    report(`ouverture de l’album ${name.split('/').pop()}, ms`, Date.now() - start);
  }
  // Seules les vignettes à l’écran sont demandées.
  const onScreen = '[...document.querySelectorAll("#album .thumb")].filter((f) => f.getBoundingClientRect().top < innerHeight)';
  report('vignettes à l’écran (photos 4000×3000), ms', await until(`return ${onScreen}.every((f) => f.querySelector("img")?.naturalWidth > 0)`, 60000));
  report('vignettes à l’écran, nombre', await js(`return ${onScreen}.length`));
  report('vignettes calculées, nombre', await js('return [...document.querySelectorAll("#album .thumb img")].filter((i) => i.naturalWidth > 0).length'));
  report('mémoire après vignettes, Mo', memory());
  report('accueil, ms', await nav('home', settled));
  await sleep(3000);
  const before = cpu();
  await sleep(20000);
  report('processeur au repos sur 20 s, s', cpu() - before);
  await call('DELETE', `/session/${session}`);
} catch (error) {
  console.log('ÉCHEC', error.message);
  process.exitCode = 1;
} finally {
  driver.kill();
}
