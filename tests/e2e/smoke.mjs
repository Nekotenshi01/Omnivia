// Essai de bout en bout de la vraie application (Linux, WebDriver), sans dépendance.
// Lancement : voir README. Les boîtes de dialogue natives ne sont pas pilotables ici.
import { spawn } from 'node:child_process';
import { existsSync, mkdirSync, mkdtempSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join, resolve } from 'node:path';

const app = resolve(process.argv[2] ?? 'target/debug/omnivia');
const shots = process.argv[3];
const root = mkdtempSync(join(tmpdir(), 'omnivia-e2e-'));
const env = { ...process.env, HOME: root, XDG_CONFIG_HOME: join(root, 'config'), OMNIVIA_DATA_DIR: join(root, 'data') };
for (const dir of ['config', 'Images', 'Videos', 'Musique']) mkdirSync(join(root, dir));
const media = (path, content) => { mkdirSync(join(root, 'Images', path, '..'), { recursive: true }); writeFileSync(join(root, 'Images', path), content); };
media('2025/Septembre 2025/a.jpg', 'un');
media('2025/Août 2025/b.jpg', 'deux');
media('2025/Août 2025/copie.jpg', 'un');
media('2025/brouillon.gif', 'trois');
writeFileSync(join(root, 'config', 'user-dirs.dirs'), 'XDG_PICTURES_DIR="$HOME/Images"\nXDG_VIDEOS_DIR="$HOME/Videos"\nXDG_MUSIC_DIR="$HOME/Musique"\n');

const driver = spawn('tauri-driver', [], { env, stdio: 'ignore' });
const sleep = (ms) => new Promise((done) => setTimeout(done, ms));
const failures = [];
const check = (name, ok, detail = '') => { console.log(`${ok ? 'OK ' : 'ÉCHEC'} ${name}${ok ? '' : ` : ${detail}`}`); if (!ok) failures.push(name); };

let session;
async function call(method, path, body) {
  const response = await fetch(`http://127.0.0.1:4444${path}`, { method, headers: { 'Content-Type': 'application/json' }, body: body && JSON.stringify(body) });
  const { value } = await response.json();
  if (!response.ok) throw new Error(JSON.stringify(value));
  return value;
}
const js = (script, ...args) => call('POST', `/session/${session}/execute/sync`, { script, args });
async function until(script, label) {
  for (let i = 0; i < 100; i += 1) { if (await js(script)) return true; await sleep(100); }
  check(label, false, 'délai dépassé'); return false;
}
async function open() {
  ({ sessionId: session } = await call('POST', '/session', { capabilities: { alwaysMatch: { 'tauri:options': { application: app } } } }));
  await until('return document.body?.dataset.ready === "true"', 'chargement');
  await js('window.errors = []; addEventListener("error", e => errors.push(e.message)); document.addEventListener("securitypolicyviolation", e => errors.push("CSP " + e.violatedDirective));');
}
const close = () => call('DELETE', `/session/${session}`);
const click = async (selector) => { await js('document.querySelector(arguments[0]).click()', selector); await sleep(150); };
const text = (selector) => js('return document.querySelector(arguments[0])?.textContent ?? ""', selector);
const shot = async (name) => { if (shots) { await sleep(700); writeFileSync(join(shots, `${name}.png`), Buffer.from(await call('GET', `/session/${session}/screenshot`), 'base64')); } };

const counter2 = (label) => js('return [...document.querySelectorAll("#analysis li")].find(li => li.firstChild.textContent === arguments[0])?.lastChild.textContent ?? ""', label);

try {
  await sleep(1000);
  await open();
  const expected = ['Accueil', 'Images', 'Vidéos', 'Musique', 'Albums et dossiers', 'Favoris', 'Récents', 'Recherche', 'Paramètres'];
  const labels = await js('return [...document.querySelectorAll(".nav-item span")].map(n => n.textContent)');
  check('neuf entrées de navigation', JSON.stringify(labels) === JSON.stringify(expected), labels);
  check('trois dossiers du système enregistrés', (await text('#view')).includes('3 actif(s) sur 3'), await text('#view'));
  const counter = (label) => js('return [...document.querySelectorAll("#analysis li")].find(li => li.firstChild.textContent === arguments[0])?.lastChild.textContent ?? ""', label);
  const settled = 'return document.querySelector("#analysis [role=status]")?.textContent.startsWith("À jour")';
  await until(settled, 'analyse initiale terminée');
  check('quatre images comptées', (await counter('Images')) === '4', await counter('Images'));
  check('doublon signalé', (await counter('Contenus en double')) === '1');
  await shot('accueil');

  // Albums = dossiers physiques.
  await click('[data-view-id="albums"]');
  const openFirst = async (name) => { await until(`return !!document.querySelector('[aria-label="Ouvrir l’album ${name}"]')`, `album ${name}`); await click(`[aria-label="Ouvrir l’album ${name}"]`); };
  await openFirst(join(root, 'Images'));
  await openFirst('2025');
  await until('return (document.querySelector("#album")?.textContent ?? "").includes("Septembre 2025")', 'sous-albums');
  const albumText = await text('#album');
  check('sous-albums et fichier du dossier parent', ['Août 2025', 'Septembre 2025', 'brouillon.gif'].every((name) => albumText.includes(name)), albumText);
  // Un fichier ajouté hors d’Omnivia apparaît sans action.
  media('2025/ajout.png', 'quatre');
  await until('return (document.querySelector("#album")?.textContent ?? "").includes("ajout.png")', 'ajout externe visible');
  check('ajout externe visible', (await text('#album')).includes('ajout.png'));
  await shot('albums-2025');
  await click('[data-view-id="home"]');
  const ids = ['home', 'images', 'videos', 'music', 'albums', 'favorites', 'recent', 'search', 'settings'];
  for (const [index, id] of ids.entries()) {
    await click(`[data-view-id="${id}"]`);
    const title = await text('#title');
    const current = await js('return [...document.querySelectorAll(".nav-item[aria-current=page]")].map(n => n.dataset.viewId).join()');
    check(`vue ${id}`, title === expected[index] && current === id, `${title} / ${current}`);
    if (['images', 'video', 'videos', 'music', 'favorites', 'recent', 'search'].includes(id)) {
      check(`${id} annoncé non disponible`, (await text('#view .badge')).includes('Non disponible'));
    }
    if (['images', 'settings'].includes(id)) await shot(id);
  }

  // Réglages
  await click('[data-theme-set="light"]');
  await click('[data-style-set="verre"]');
  await click('.swatch[data-hue="215"]');
  await click('#motion');
  // Exclusions : ajout, doublon, saisie invalide
  const add = async (kind, value) => { await js('const i = document.querySelector(arguments[0]); i.value = arguments[1]; i.form.requestSubmit()', `#add-${kind}`, value); await sleep(300); };
  await add('extension', '.TMP');
  check('exclusion ajoutée', (await text('#exclusions')).includes('tmp'));
  await add('extension', 'tmp');
  check('doublon refusé avec message', (await text('#banner')).includes('existe déjà'), await text('#banner'));
  await add('name', '*');
  check('saisie invalide refusée', (await text('#banner')).includes('non valide'), await text('#banner'));
  await add('name', '<img src=x>');
  check('caractères interdits refusés', (await js('return document.querySelectorAll("#exclusions img").length')) === 0);
  // L’extension exclue disparaît de l’index et des compteurs.
  await add('extension', 'gif');
  await click('[data-view-id="home"]');
  await until('return [...document.querySelectorAll("#analysis li")].some(li => li.firstChild.textContent === "Images" && li.lastChild.textContent === "4")', 'compteur après exclusion');
  check('fichier exclu non compté', (await counter('Images')) === '4', await counter('Images'));
  await click('[data-view-id="settings"]');
  await click('#roots li:first-child .switch');
  await sleep(300);
  check('emplacement désactivé', (await text('#roots li:first-child')).includes('Désactivé'));
  check('aucun retrait proposé pour un dossier du système', (await js('return document.querySelectorAll("#roots .icon-only").length')) === 0);
  await shot('settings-clair-verre');
  check('aucune erreur de script ni de CSP', (await js('return errors.length')) === 0, await js('return errors.join(" | ")'));
  await close();

  // Relance : tout doit être retrouvé.
  await sleep(500);
  await open();
  const restored = await js('const d = document.documentElement.dataset; return [d.theme, d.style, d.motion, document.documentElement.style.getPropertyValue("--accent-hue")].join()');
  check('apparence persistée', restored === 'light,verre,reduced,215', restored);
  await click('[data-view-id="settings"]');
  check('exclusion persistée', (await text('#exclusions')).includes('tmp'));
  check('désactivation persistée', (await text('#roots li:first-child')).includes('Désactivé'));
  await click('[data-view-id="home"]');
  await until('return document.querySelector("#analysis [role=status]")?.textContent.startsWith("À jour")', 'analyse après relance');
  check('emplacement désactivé non compté', (await counter2('Images')) === '0', await counter2('Images'));
  await click('#analyze');
  await until('return document.querySelector("#analysis [role=status]")?.textContent.startsWith("À jour")', 'analyse manuelle');
  await click('[data-view-id="settings"]');
  await click('[data-lang-set="en"]');
  check('anglais appliqué', (await text('#title')) === 'Settings', await text('#title'));
  await click('[data-lang-set="fr"]');
  await click('#roots li:nth-child(2) .switch');
  await close();

  // Base endommagée : message clair, fichier conservé.
  rmSync(join(root, 'data'), { recursive: true });
  mkdirSync(join(root, 'data'));
  writeFileSync(join(root, 'data', 'omnivia.sqlite'), 'x'.repeat(4096));
  await sleep(500);
  ({ sessionId: session } = await call('POST', '/session', { capabilities: { alwaysMatch: { 'tauri:options': { application: app } } } }));
  await until('return !!document.querySelector("#banner .alert")', 'bandeau d’erreur');
  check('base endommagée signalée', (await text('#banner')).includes('endommagée'), await text('#banner'));
  check('base endommagée conservée', existsSync(join(root, 'data', 'omnivia.sqlite')));
  await shot('erreur-base');
  await close();
} catch (error) {
  check('déroulement', false, error.message);
} finally {
  driver.kill();
  rmSync(root, { recursive: true, force: true });
}
process.exit(failures.length ? 1 : 0);
