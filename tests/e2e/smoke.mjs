// Essai de bout en bout de la vraie application (Linux, WebDriver), sans dépendance.
// Lancement : voir README. Les boîtes de dialogue natives ne sont pas pilotables ici.
import { spawn } from 'node:child_process';
import { existsSync, mkdirSync, mkdtempSync, readdirSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join, resolve } from 'node:path';
import { crc32, deflateSync } from 'node:zlib';

const app = resolve(process.argv[2] ?? 'target/debug/omnivia');
const shots = process.argv[3];
// Un port par essai : plusieurs tailles peuvent tourner en même temps.
const port = Number(process.env.OMNIVIA_E2E_PORT ?? 4444);
const root = mkdtempSync(join(tmpdir(), 'omnivia-e2e-'));
const env = { ...process.env, HOME: root, XDG_CONFIG_HOME: join(root, 'config'), OMNIVIA_DATA_DIR: join(root, 'data'), OMNIVIA_TEST_TRASH: join(root, 'corbeille'), OMNIVIA_TEST_SHARE: join(root, 'partage'), OMNIVIA_TEST_PRINT: join(root, 'impression'), OMNIVIA_TEST_PICK: join(root, 'ailleurs', 'venu.png') };
for (const dir of ['config', 'corbeille', 'partage', 'impression', 'ailleurs', 'Images', 'Videos', 'Musique']) mkdirSync(join(root, dir));
const media = (path, content) => { mkdirSync(join(root, 'Images', path, '..'), { recursive: true }); writeFileSync(join(root, 'Images', path), content); };
// Vraie image PNG d’une couleur unie (l’extension n’a pas d’importance pour le décodage).
const png = (red) => {
  const chunk = (kind, data) => {
    const body = Buffer.concat([Buffer.from(kind), data]);
    const head = Buffer.alloc(4); head.writeUInt32BE(data.length);
    const tail = Buffer.alloc(4); tail.writeUInt32BE(crc32(body));
    return Buffer.concat([head, body, tail]);
  };
  const header = Buffer.alloc(13); header.writeUInt32BE(40, 0); header.writeUInt32BE(30, 4); header.set([8, 2, 0, 0, 0], 8);
  const line = Buffer.concat([Buffer.from([0]), Buffer.alloc(120, Buffer.from([red, 90, 160]))]);
  return Buffer.concat([Buffer.from([137, 80, 78, 71, 13, 10, 26, 10]), chunk('IHDR', header), chunk('IDAT', deflateSync(Buffer.concat(Array(30).fill(line)))), chunk('IEND', Buffer.alloc(0))]);
};
const file = (path) => join(root, 'Images', path);
media('2025/Septembre 2025/a.jpg', png(200));
media('2025/Août 2025/b.jpg', png(40));
media('2025/Août 2025/copie.jpg', png(200));
media('2025/brouillon.gif', 'trois');
writeFileSync(join(root, 'config', 'user-dirs.dirs'), 'XDG_PICTURES_DIR="$HOME/Images"\nXDG_VIDEOS_DIR="$HOME/Videos"\nXDG_MUSIC_DIR="$HOME/Musique"\n');

// WAV muet avec ses étiquettes (bloc INFO).
const wav = (seconds, title, artist, album) => {
  const chunk = (id, body) => {
    const head = Buffer.alloc(8); head.write(id); head.writeUInt32LE(body.length, 4);
    return Buffer.concat([head, body, Buffer.alloc(body.length % 2)]);
  };
  const format = Buffer.alloc(16);
  [1, 1].forEach((v, i) => format.writeUInt16LE(v, i * 2)); format.writeUInt32LE(8000, 4); format.writeUInt32LE(16000, 8); format.writeUInt16LE(2, 12); format.writeUInt16LE(16, 14);
  const info = Buffer.concat([Buffer.from('INFO'), ...[['INAM', title], ['IART', artist], ['IPRD', album]].map(([id, text]) => chunk(id, Buffer.from(`${text}\0`)))]);
  const body = Buffer.concat([Buffer.from('WAVE'), chunk('fmt ', format), chunk('data', Buffer.alloc(seconds * 16000)), chunk('LIST', info)]);
  return chunk('RIFF', body);
};
const driver = spawn('tauri-driver', ['--port', String(port), '--native-port', String(port + 1)], { env, stdio: process.env.CI ? 'inherit' : 'ignore' });
const sleep = (ms) => new Promise((done) => setTimeout(done, ms));
const failures = [];
const check = (name, ok, detail = '') => { console.log(`${ok ? 'OK ' : 'ÉCHEC'} ${name}${ok ? '' : ` : ${detail}`}`); if (!ok) failures.push(name); };

let session;
async function call(method, path, body) {
  // Un appel resté sans réponse doit dire lequel, sans attendre cinq minutes.
  const response = await fetch(`http://127.0.0.1:${port}${path}`, { method, headers: { 'Content-Type': 'application/json' }, body: body && JSON.stringify(body), signal: AbortSignal.timeout(90000) })
    .catch((error) => { throw new Error(`${method} ${path.replace(/[0-9a-f-]{32,}/, '…')} : ${error.cause?.message ?? error.message}`); });
  const { value } = await response.json();
  if (!response.ok) throw new Error(JSON.stringify(value));
  return value;
}
const js = (script, ...args) => call('POST', `/session/${session}/execute/sync`, { script, args });
async function until(script, label) {
  for (let i = 0; i < 100; i += 1) { if (await js(script)) return true; await sleep(100); }
  check(label, false, 'délai dépassé'); return false;
}
async function open(args = []) {
  ({ sessionId: session } = await call('POST', '/session', { capabilities: { alwaysMatch: { 'tauri:options': { application: app, args } } } }));
  await until('return document.body?.dataset.ready === "true"', 'chargement');
  // Taille de fenêtre au choix, pour revoir l’agencement : OMNIVIA_E2E_SIZE=1920x1080.
  if (process.env.OMNIVIA_E2E_SIZE) {
    const [width, height] = process.env.OMNIVIA_E2E_SIZE.split('x').map(Number);
    await call('POST', `/session/${session}/window/rect`, { x: 0, y: 0, width, height });
  }
  await js('window.errors = []; addEventListener("error", e => errors.push(e.message)); document.addEventListener("securitypolicyviolation", e => errors.push("CSP " + e.violatedDirective));');
}
const close = () => call('DELETE', `/session/${session}`);
const click = async (selector) => { await js('document.querySelector(arguments[0]).click()', selector); await sleep(150); };
const text = (selector) => js('return document.querySelector(arguments[0])?.textContent ?? ""', selector);
const shot = async (name) => { if (shots) { await sleep(700); writeFileSync(join(shots, `${name}.png`), Buffer.from(await call('GET', `/session/${session}/screenshot`), 'base64')); } };

const counter = (label) => js('return [...document.querySelectorAll("#analysis li")].find(li => li.firstChild.textContent === arguments[0])?.lastChild.textContent ?? ""', label);
const total = (key) => js('return document.querySelector(`[data-count=${arguments[0]}]`)?.textContent ?? ""', key);

try {
  await sleep(1000);
  await open();
  const expected = ['Accueil', 'Images', 'Vidéos', 'Musique', 'Albums', 'Doublons', 'Favoris', 'Récents', 'Recherche', 'Paramètres'];
  const labels = await js('return [...document.querySelectorAll(".nav-item span")].map(n => n.textContent)');
  check('dix entrées de navigation', JSON.stringify(labels) === JSON.stringify(expected), labels);
  check('trois dossiers du système enregistrés', (await text('#view')).includes('3 actifs sur 3'), await text('#view'));
  const settled = 'return document.querySelector("#analysis [role=status]")?.textContent.startsWith("À jour")';
  await until(settled, 'analyse initiale terminée');
  check('quatre images comptées', (await total('images')) === '4', await total('images'));
  check('doublon signalé', (await counter('Contenus en double')) === '1');
  await shot('accueil');

  // Albums = dossiers physiques.
  await click('[data-view-id="albums"]');
  const openFirst = async (name) => { await until(`return !!document.querySelector('[data-name="${name}"]')`, `album ${name}`); await click(`[data-name="${name}"]`); };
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
  const ids = ['home', 'images', 'videos', 'music', 'albums', 'duplicates', 'favorites', 'recent', 'search', 'settings'];
  for (const [index, id] of ids.entries()) {
    await click(`[data-view-id="${id}"]`);
    const title = await text('#title');
    const current = await js('return [...document.querySelectorAll(".nav-item[aria-current=page]")].map(n => n.dataset.viewId).join()');
    // L’album ouvert plus haut est gardé : le titre est alors le nom de son dossier.
    const wanted = id === 'albums' ? '2025' : expected[index];
    check(`vue ${id}`, title === wanted && current === id, `${title} / ${current}`);
    if (['favorites', 'recent', 'search'].includes(id)) {
      await until('return !!document.querySelector("#results .empty")', `${id} vide`);
      check(`${id} vide mais disponible`, !(await text('#view')).includes('Non disponible'), await text('#view'));
    }
    if (id === 'settings') await shot(id);
  }

  const count = (selector) => js('return document.querySelectorAll(arguments[0]).length', selector);
  const appears = (selector, label) => until(`return !!document.querySelector(${JSON.stringify(selector)})`, label);
  const says = (selector, part, label) => until(`return (document.querySelector(${JSON.stringify(selector)})?.textContent ?? "").includes(${JSON.stringify(part)})`, label);
  const type = (selector, value) => js('document.querySelector(arguments[0]).value = arguments[1]', selector, value);
  const confirm = async (label) => { await appears('#confirm.is-open, #confirm[open], #confirm', label); await click('#confirm-ok'); };
  const submit = async (selector) => { await js('document.querySelector(arguments[0]).form.requestSubmit()', selector); await sleep(150); };

  // Bibliothèque : un contenu une seule fois, miniatures.
  await click('[data-view-id="images"]');
  await appears('#library', 'bibliothèque d’images');
  check('chaque contenu une seule fois', (await count('#library li')) === 4, await text('#library'));
  check('deux emplacements annoncés', (await text('#library')).includes('2 emplacements'), await text('#library'));
  await until('return [...document.querySelectorAll("#library .thumb img")].filter(i => i.naturalWidth > 0).length === 2', 'miniatures chargées');
  await shot('images');

  // Doublons : rien d’automatique, décisions réversibles.
  await click('[data-view-id="duplicates"]');
  await appears('.duplicate', 'groupe de doublons');
  check('un groupe avec ses deux chemins', (await count('.duplicate li')) === 2, await text('#view'));
  await shot('doublons');
  await click('[data-decision="kept"]');
  await says('#view', 'Aucun doublon', 'conservé');
  await click('[data-filter="kept"]');
  await appears('.duplicate', 'liste des conservés');
  await click('[data-decision="none"]');
  await click('[data-filter="open"]');
  await appears('[data-decision="kept"]', 'de nouveau à traiter');
  check('rien envoyé à la corbeille sans demande', readdirSync(join(root, 'corbeille')).length === 0);
  await click('.duplicate li .icon-only[aria-label$="copie.jpg"]');
  check('confirmation avant la corbeille', (await text('#confirm-text')).includes('copie.jpg'), await text('#confirm-text'));
  await confirm('confirmation');
  await says('#view', 'Aucun doublon', 'copie supprimée');
  check('copie à la corbeille, original intact', existsSync(join(root, 'corbeille', 'copie.jpg')) && existsSync(file('2025/Septembre 2025/a.jpg')));

  // Fiche : renommage, date lue dans le nom, saisie puis écriture.
  await click('[data-view-id="images"]');
  await appears('[data-name="b.jpg"]', 'image b');
  await click('[data-name="b.jpg"]');
  await appears('#viewer', 'visionneuse');
  await click('#open-sheet');
  await appears('#new-name', 'fiche');
  await type('#new-name', 'b.15.01.2010.jpg');
  await submit('#new-name');
  await confirm('renommage');
  await says('#banner', 'renommé', 'fichier renommé');
  check('renommé sur le disque', existsSync(file('2025/Août 2025/b.15.01.2010.jpg')) && !existsSync(file('2025/Août 2025/b.jpg')));
  check('date du nom retenue', (await text('#dates li:first-child')).includes('Lue dans le nom') && (await text('#dates li:first-child')).includes('Utilisée'), await text('#dates'));
  check('date retenue visible sous le champ', (await text('#date-used')).includes('15/01/2010') && (await text('#date-used')).includes('Lue dans le nom'), await text('#date-used'));
  check('date utilisée proposée dans le champ', (await js('return document.querySelector("#field-date").value')).startsWith('2010-01-15'), await js('return document.querySelector("#field-date").value'));
  const before = readFileSync(file('2025/Août 2025/b.15.01.2010.jpg'));
  await type('#field-title', 'Plage <b>');
  await click('#save');
  await says('#banner', 'Enregistré dans Omnivia', 'saisie enregistrée');
  check('fichier inchangé après saisie', readFileSync(file('2025/Août 2025/b.15.01.2010.jpg')).equals(before));
  check('date montrée mais non saisie : son origine ne change pas', (await text('#date-used')).includes('Lue dans le nom'), await text('#date-used'));
  check('distinction base / fichier', (await text('[data-in-file="title"]')).includes('rien'), await text('[data-in-file="title"]'));
  await click('#write');
  check('écriture confirmée ancien → nouveau', (await text('#confirm-text')).includes('« rien » devient « Plage <b> »'), await text('#confirm-text'));
  await confirm('écriture');
  await says('#banner', 'Fichier modifié', 'fichier écrit');
  check('titre lu dans le fichier', (await text('[data-in-file="title"]')).includes('Plage <b>'), await text('[data-in-file="title"]'));
  check('contenu du fichier modifié', readFileSync(file('2025/Août 2025/b.15.01.2010.jpg')).includes('Plage &lt;b&gt;'));
  check('original sauvegardé', readdirSync(join(root, 'data', 'sauvegardes')).some((name) => readFileSync(join(root, 'data', 'sauvegardes', name)).equals(before)));
  check('XMP affiché', (await text('#view details[data-group="xmp"]')).includes('dc:title'));
  check('aucun balisage injecté', (await count('#view b b')) === 0);
  await shot('fiche');
  await js('document.querySelector("#field-title").closest("section").scrollIntoView()');
  await shot('fiche-champs');
  await js('document.querySelector("#locations").closest("section").scrollIntoView()');
  await shot('fiche-emplacements');

  // Recherche : saisie, accents, dates, albums, filtre et absence de résultat.
  const seek = async (value) => { await js('const i = document.querySelector("#query"); i.value = arguments[0]; i.dispatchEvent(new Event("input", { bubbles: true }))', value); await sleep(400); };
  const found = () => js('return [...document.querySelectorAll("#results .media")].map(n => n.dataset.name).sort().join()');
  await click('[data-view-id="search"]');
  check('champ de recherche prêt à la frappe', (await js('return document.activeElement?.id')) === 'query');
  await seek('PLAGE');
  await until('return document.querySelectorAll("#results .media").length === 1', 'titre trouvé');
  check('recherche par titre', (await found()) === 'b.15.01.2010.jpg', await found());
  await seek('aout 2025');
  await appears('#album-hits li', 'album trouvé sans accent');
  check('album trouvé sans accent', (await text('#album-hits')).includes('Août 2025'), await text('#results'));
  await seek('janvier 2010');
  await until('return document.querySelectorAll("#results .media").length === 1 && !document.querySelector("#album-hits")', 'recherche par date');
  check('recherche par date', (await found()) === 'b.15.01.2010.jpg', await found());
  await shot('recherche');
  await click('[data-kind="video"]');
  await appears('#clear-query', 'aucun résultat dans les vidéos');
  await click('[data-kind="all"]');
  await seek('<b>introuvable');
  await says('#results', '« <b>introuvable »', 'message sans résultat');
  check('saisie affichée comme du texte', (await count('#results .empty b')) === 0);
  await click('#clear-query');
  await says('#results', 'Tapez un mot', 'recherche effacée');

  // Favoris : étoile de la visionneuse, touche S, fiche.
  await seek('plage');
  await appears('#results .media', 'résultat à ouvrir');
  await click('#results .media');
  await appears('#favorite:not(:disabled)', 'étoile prête');
  await click('#favorite');
  await until('return document.querySelector("#favorite").getAttribute("aria-pressed") === "true"', 'favori ajouté');
  await shot('visionneuse-favori');
  await js('document.dispatchEvent(new KeyboardEvent("keydown", { key: "s", bubbles: true }))');
  await until('return document.querySelector("#favorite").getAttribute("aria-pressed") === "false"', 'touche S');
  await click('#favorite');
  await until('return document.querySelector("#favorite").getAttribute("aria-pressed") === "true"', 'favori remis');
  await click('#open-sheet');
  await appears('#file-actions #favorite', 'étoile sur la fiche');
  check('étoile pleine sur la fiche', (await js('return document.querySelector("#favorite").getAttribute("aria-pressed")')) === 'true');
  await click('#back');
  await appears('#viewer', 'retour à la visionneuse, page précédente');
  await click('#back');
  await appears('#query', 'retour à la recherche');
  check('recherche gardée au retour', (await js('return document.querySelector("#query").value')) === 'plage');
  await click('[data-view-id="favorites"]');
  await appears('#results .fav-mark', 'favori listé');
  check('un seul favori', (await found()) === 'b.15.01.2010.jpg', await found());
  await shot('favoris');

  // Récents : ce qui a été ouvert, puis liste effacée sans toucher aux fichiers.
  await click('[data-view-id="recent"]');
  await appears('[data-period="recent.today"] .media', 'fichiers récents');
  check('fichier ouvert parmi les récents', (await found()).includes('b.15.01.2010.jpg'), await found());
  await shot('recents');
  await click('#clear-recents');
  check('effacer la liste ne supprime rien', (await text('#confirm-text')).includes('Aucun fichier n’est supprimé'));
  await confirm('liste effacée');
  await says('#results', 'Aucun fichier ouvert', 'récents vides');
  check('fichier toujours sur le disque', existsSync(file('2025/Août 2025/b.15.01.2010.jpg')));

  // Couverture choisie depuis un album.
  await click('[data-view-id="albums"]');
  await appears('[data-name="Août 2025"]', 'album 2025');
  await click('[data-name="Août 2025"]');
  await appears('[data-name="b.15.01.2010.jpg"]', 'album Août');
  await click('[data-name="b.15.01.2010.jpg"]');
  await appears('#viewer', 'visionneuse depuis l’album');
  await click('#open-sheet');
  await appears('#set-cover', 'choix de couverture');
  await click('#set-cover');
  await says('#banner', 'Couverture choisie', 'couverture enregistrée');
  await click('#back');
  await appears('#viewer', 'retour à la visionneuse');
  await click('#back');
  await appears('#auto-cover', 'retour à la couverture automatique');
  await click('#trail button:nth-child(5)');
  await until('return !!document.querySelector(`[data-name="Août 2025"] .thumb img`)?.naturalWidth', 'couverture affichée');
  await shot('albums-couvertures');

  // Chaque code d’erreur a une page et ses textes, dans les deux langues.
  const holes = await js(`const done = arguments[arguments.length - 1]; return Promise.all([import('./components/faults.js'), import('./i18n/fr.js'), import('./i18n/en.js')]).then(([{ FAULTS }, ...words]) => words.flatMap(({ default: w }) => [
    ...Object.entries(FAULTS).flatMap(([code, [type]]) => ['fault.' + code, 'error.' + code, 'fault.type.' + type, 'fault.help.' + type].filter((key) => !w[key])),
    ...Object.keys(w).filter((key) => key.startsWith('error.') && !(key.slice(6) in FAULTS))]))`);
  check('chaque erreur a sa page', Array.isArray(holes) && !holes.length, holes);

  // Réglages
  await click('[data-view-id="settings"]');
  await click('[data-theme-set="light"]');
  await click('.swatch[data-accent="#0a8f8f"]');
  await click('#motion');
  await click('#date-from-name');
  check('reconnaissance des dates désactivée', (await js('return document.querySelector("#date-from-name").getAttribute("aria-checked")')) === 'false');
  // Exclusions : ajout, doublon, saisie invalide
  const add = async (kind, value) => { await js('const i = document.querySelector(arguments[0]); i.value = arguments[1]; i.form.requestSubmit()', `#add-${kind}`, value); await sleep(300); };
  await add('extension', '.TMP');
  check('exclusion ajoutée', (await text('#exclusions')).includes('tmp'));
  await add('extension', 'tmp');
  await click('#banner [data-more]');
  await appears('.modal .fault[data-type=place]', 'détail de l’erreur');
  await click('#fault-close');
  check('doublon refusé avec message', (await text('#banner')).includes('existe déjà'), await text('#banner'));
  await add('name', '*');
  check('saisie invalide refusée', (await text('#banner')).includes('non valide'), await text('#banner'));
  await add('name', '<img src=x>');
  check('caractères interdits refusés', (await js('return document.querySelectorAll("#exclusions img").length')) === 0);
  // L’extension exclue disparaît de l’index et des compteurs.
  await add('extension', 'gif');
  await click('[data-view-id="home"]');
  await until('return document.querySelector("[data-count=images]")?.textContent === "3"', 'compteur après exclusion');
  await until('return document.querySelectorAll(".mosaic[data-mosaic=image] img.is-ready").length > 0', 'mosaïque de l’accueil');
  check('fichier exclu non compté', (await total('images')) === '3', await total('images'));
  await click('[data-view-id="settings"]');
  await click('#roots li:first-child .switch');
  await sleep(300);
  check('emplacement désactivé', (await text('#roots li:first-child')).includes('Désactivé'));
  check('aucun retrait proposé pour un dossier du système', (await js('return document.querySelectorAll("#roots .icon-only").length')) === 0);
  await shot('settings-clair');
  check('aucune erreur de script ni de CSP', (await js('return errors.length')) === 0, await js('return errors.join(" | ")'));
  await close();

  // Relance : tout doit être retrouvé.
  await sleep(500);
  await open();
  const restored = await js('const d = document.documentElement.dataset; return [d.theme, d.motion, document.documentElement.style.getPropertyValue("--accent")].join()');
  check('apparence persistée', restored === 'light,reduced,#0a8f8f', restored);
  await click('[data-view-id="settings"]');
  check('réglage de date persisté', (await js('return document.querySelector("#date-from-name").getAttribute("aria-checked")')) === 'false');
  check('exclusion persistée', (await text('#exclusions')).includes('tmp'));
  check('désactivation persistée', (await text('#roots li:first-child')).includes('Désactivé'));
  await click('[data-view-id="home"]');
  await until('return document.querySelector("#analysis [role=status]")?.textContent.startsWith("À jour")', 'analyse après relance');
  check('emplacement désactivé non compté', (await total('images')) === '0', await total('images'));
  await click('#analyze');
  await until('return document.querySelector("#analysis [role=status]")?.textContent.startsWith("À jour")', 'analyse manuelle');
  await says('#toasts', 'Analyse terminée', 'fin d’analyse annoncée');
  await click('[data-view-id="settings"]');
  await click('[data-lang-set="en"]');
  check('anglais appliqué', (await text('#title')) === 'Settings', await text('#title'));
  await click('[data-lang-set="fr"]');
  await click('#roots li:nth-child(2) .switch');
  await sleep(300);

  // --- Visionneuse, lecteur et diaporama ---
  await click('#roots li:first-child .switch');
  await js('window.errors = []');
  // TIFF d’un pixel, non compressé : la WebView ne le lit pas, il est converti.
  const tiff = () => {
    const tags = [[256, 3, 1], [257, 3, 1], [258, 3, 8], [259, 3, 1], [262, 3, 1], [273, 4, 122], [277, 3, 1], [278, 3, 1], [279, 4, 1]];
    const out = Buffer.alloc(123);
    out.write('II'); out.writeUInt16LE(42, 2); out.writeUInt32LE(8, 4); out.writeUInt16LE(tags.length, 8);
    tags.forEach(([tag, type, value], i) => {
      const at = 10 + i * 12;
      out.writeUInt16LE(tag, at); out.writeUInt16LE(type, at + 2); out.writeUInt32LE(1, at + 4); out.writeUInt32LE(value, at + 8);
    });
    out[122] = 128;
    return out;
  };
  media('2025/Septembre 2025/dessin.svg', '<svg xmlns="http://www.w3.org/2000/svg" width="40" height="30"><script>parent.hacked=1</script><rect width="40" height="30" fill="#864"/></svg>');
  media('2025/Septembre 2025/scan.tiff', tiff());
  media('2025/film.mp4', 'pas une vraie vidéo');
  const key = async (name) => { await js('document.body.dispatchEvent(new KeyboardEvent("keydown", { key: arguments[0], bubbles: true }))', name); await sleep(200); };
  const shownImage = 'return document.querySelector("#stage img")?.naturalWidth > 0';

  await click('[data-view-id="albums"]');
  await appears(`[data-name="${join(root, 'Images')}"], #trail`, 'albums');
  await js('document.querySelector("#trail button")?.click()');
  await openFirst(join(root, 'Images'));
  await openFirst('2025');
  await openFirst('Septembre 2025');
  await appears('[data-name="scan.tiff"]', 'nouveaux fichiers');
  await click('[data-name="a.jpg"]');
  await appears('#viewer', 'visionneuse');
  await until(shownImage, 'image affichée');
  check('position dans l’album', (await text('#viewer-name')).includes('a.jpg1 sur 3'), await text('#viewer-name'));
  await click('#zoom-in');
  check('zoom', (await text('#zoom-level')) === '125 %', await text('#zoom-level'));
  await click('#rotate');
  await js('document.body.dispatchEvent(new KeyboardEvent("keydown", { key: "ArrowRight", shiftKey: true, bubbles: true }))');
  // L’image d’essai fait 40 × 30 : le déplacement s’arrête à la moitié de sa hauteur agrandie.
  check('image agrandie déplacée au clavier, sans sortir de la scène', (await js('return document.querySelector("#stage img").style.transform')).includes('translate(-18.75px'), await js('return document.querySelector("#stage img").style.transform'));
  check('rotation d’affichage', (await js('return document.querySelector("#stage img").style.transform')).includes('rotate(90deg)'));
  await says('#info', 'Septembre 2025', 'informations');
  check('informations du fichier', (await text('#info')).includes('40 × 30'), await text('#info'));
  await shot('visionneuse');
  await key('ArrowRight');
  await until(shownImage, 'image vectorielle');
  check('SVG affiché sans exécuter son script', (await text('#viewer-name')).includes('dessin.svg') && (await js('return window.hacked === undefined')));
  await key('f');
  check('plein écran', (await js('return document.body.classList.contains("has-full")')));
  await key('ArrowRight');
  await until(shownImage, 'TIFF converti');
  check('TIFF affiché, plein écran conservé', (await text('#viewer-name')).includes('scan.tiff') && (await count('.frame.is-full')) === 1);
  await key('Escape');
  check('Échap quitte le plein écran', (await count('.frame.is-full')) === 0 && (await count('#viewer')) === 1);
  await click('#play');
  await appears('#slideshow', 'diaporama depuis la visionneuse');
  check('diaporama à partir de l’image affichée', (await text('#slide-position')).includes('scan.tiff'), await text('#slide-position'));
  await click('#quit');
  await appears('#viewer', 'retour à la visionneuse');
  check('même image au retour', (await text('#viewer-name')).includes('scan.tiff'), await text('#viewer-name'));
  await click('#open-album');
  await appears('#slideshow-open', 'retour à l’album');
  check('lien vers l’album physique', (await text('#trail')).includes('Septembre 2025'), await text('#trail'));

  await click('#back');
  await appears('#viewer', 'retour de l’album à l’image');
  check('retour à la page précédente', (await text('#viewer-name')).includes('scan.tiff'), await text('#viewer-name'));

  // Actions au-dessus de l’image et au clic droit.
  const buttons = await js('return [...document.querySelectorAll(".frame-top button")].map(b => b.id)');
  check('actions au-dessus de l’image', ['back', 'favorite', 'edit', 'print', 'share', 'move', 'delete'].every((id) => buttons.includes(id)), buttons);
  await click('#delete');
  await appears('#trash-file', 'suppression depuis l’image');
  check('retirer d’Omnivia ou supprimer du disque', (await count('#hide-file, #trash-file')) === 2);
  await click('#hide-file');
  await says('#banner', 'sans toucher au disque', 'retiré d’Omnivia');
  check('retiré sans toucher au disque', existsSync(file('2025/Septembre 2025/scan.tiff')) && (await count('#viewer')) === 1 && !(await text('#viewer-name')).includes('scan.tiff'), await text('#viewer-name'));
  await click('[data-view-id="settings"]');
  await until('return [...document.querySelectorAll("#exclusions li")].some(li => li.textContent.includes("scan.tiff"))', 'exclusion du fichier');
  await js('[...document.querySelectorAll("#exclusions li")].find(li => li.textContent.includes("scan.tiff")).querySelector("button").click()');
  await click('[data-view-id="albums"]');
  await appears('[data-name="scan.tiff"]', 'fichier de nouveau visible');
  const rightClick = async (selector) => { await js('const n = document.querySelector(arguments[0]); const r = n.getBoundingClientRect(); n.dispatchEvent(new MouseEvent("contextmenu", { bubbles: true, cancelable: true, clientX: r.left + 20, clientY: r.top + 20 }))', selector); await appears('.menu', 'menu du clic droit'); };
  const menuItems = () => js('return [...document.querySelectorAll(".menu .menu-item")].map(n => n.id.slice(5))');
  await rightClick('[data-name="a.jpg"]');
  check('clic droit sur une photo', JSON.stringify(await menuItems()) === JSON.stringify(['favorite', 'edit', 'print', 'share', 'move', 'delete']), await menuItems());
  check('menu entier dans la fenêtre', await js('const r = document.querySelector(".menu").getBoundingClientRect(); return r.right <= innerWidth && r.bottom <= innerHeight && r.left >= 0 && r.top >= 0'));
  await shot('menu-photo');
  await key('Escape');
  check('Échap ferme le menu, pas l’écran', (await count('.menu')) === 0 && (await count('#album')) === 1);
  await rightClick('[data-name="a.jpg"]');
  await click('#menu-favorite');
  await rightClick('[data-name="a.jpg"]');
  await says('#menu-favorite', 'Retirer des favoris', 'favori depuis le menu');
  await click('#menu-favorite');

  // Diaporama récursif depuis l’album parent.
  await click('#trail button:nth-child(5)');
  await appears('[data-name="film.mp4"]', 'album 2025');
  await click('#slideshow-open');
  await says('#slide-count', '5 images', 'avec les sous-dossiers');
  await shot('diaporama-reglages');
  await click('#recursive');
  await says('#slide-count', '1 image', 'sans les sous-dossiers');
  await click('#recursive');
  await says('#slide-count', '5 images', 'sous-dossiers rétablis');
  await click('#delay [data-value="3"]');
  await click('#start');
  await appears('#slideshow', 'diaporama lancé');
  const slide = () => text('#slide-position');
  const seen = [await slide()];
  for (let i = 0; i < 4; i += 1) { await click('#slide-next'); seen.push(await slide()); }
  check('ordre alphabétique, sous-dossiers compris', JSON.stringify(seen.map((s) => s.replace(/\d+ sur \d+$/, ''))) === JSON.stringify(['ajout.png', 'b.15.01.2010.jpg', 'a.jpg', 'dessin.svg', 'scan.tiff']), seen);
  await until('return !document.querySelector("#unreadable").hidden || document.querySelector("#stage img").naturalWidth > 0', 'image ou message');
  await click('#slide-next');
  check('retour au début', (await slide()).includes('1 sur 5'), await slide());
  await sleep(3600);
  check('lecture automatique', (await slide()).includes('2 sur 5'), await slide());
  await click('#slide-pause');
  await sleep(3600);
  check('pause', (await slide()).includes('2 sur 5'), await slide());
  await click('#slide-previous');
  check('précédent', (await slide()).includes('1 sur 5'), await slide());
  await click('#slide-random');
  check('aléatoire', (await js('return document.querySelector("#slide-random").getAttribute("aria-pressed")')) === 'true');
  await shot('diaporama');
  await click('#slide-full');
  await appears('.is-idle #slideshow.is-full', 'Capsule masquée');
  await until('return getComputedStyle(document.querySelector("#capsule")).opacity === "0"', 'Capsule effacée');
  check('Capsule masquée en plein écran', (await js('return getComputedStyle(document.querySelector("#capsule")).pointerEvents')) === 'none');
  await key('Escape');
  await click('#quit');
  await appears('[data-name="film.mp4"]', 'diaporama quitté');

  // Vidéo illisible dans la WebView de l’essai : le repli est proposé.
  await appears('[data-name="film.mp4"] .thumb.is-made', 'vignette de secours d’une vidéo illisible');
  await click('[data-name="film.mp4"]');
  await appears('.fault[data-fault=video_unreadable] #open-external', 'repli vidéo');
  check('commandes vidéo présentes', (await count('#play, #stop, #back-10, #forward-10')) === 4);
  const tip = (id) => js('return document.getElementById(arguments[0])?.dataset.tip', id);
  for (const [id, labels] of [['order', ['Aléatoire', 'Aléatoire, les moins vues d’abord', 'Favoris uniquement', 'Lecture dans l’ordre']], ['loop', ['Répéter toute la liste', 'Répéter la vidéo', 'Répétition désactivée']]]) {
    const seen = [];
    for (const label of labels) { await click(`#${id}`); seen.push(await tip(id) === label && (await tip(`narrow-${id === 'loop' ? 'repeat' : id}`)) === label); }
    check(`bouton ${id} d’une vidéo`, seen.every(Boolean), seen);
  }
  check('aucun favori parmi les vidéos : message', (await text('#banner')).includes('Aucune vidéo'), await text('#banner'));
  check('vues et favoris lus par lot', (await js('return window.__TAURI__.core.invoke("get_facts", { ids: [1, -1] })'))?.length === 2);
  await shot('video');
  await click('#back');
  await appears('[data-name="film.mp4"]', 'retour à l’album');
  check('aucune erreur dans la visionneuse', (await js('return errors.length')) === 0, await js('return errors.join(" | ")'));

  // --- Lecteur musical ---
  mkdirSync(join(root, 'Musique', 'Aurores'));
  writeFileSync(join(root, 'Musique', 'Aurores', 'un.wav'), wav(40, 'Matin calme', 'Ada Lune', 'Aurores'));
  writeFileSync(join(root, 'Musique', 'Aurores', 'deux.wav'), wav(30, 'Le canal', 'Ada Lune', 'Aurores'));
  writeFileSync(join(root, 'Musique', 'Aurores', 'pochette.png'), png(90));
  writeFileSync(join(root, 'Musique', 'court.wav'), wav(2, 'Pluie fine', 'Trio Saule', 'Saisons'));
  const attr = (selector, name) => js('return document.querySelector(arguments[0])?.getAttribute(arguments[1])', selector, name);
  const rows = (list) => js('return [...document.querySelectorAll(arguments[0] + " li.song")].map(li => li.dataset.name)', list);
  const playing = (state) => until(`return document.querySelector("#capsule")?.dataset.state === "${state}"`, `état ${state}`);
  const title = (part) => says('#dock-title', part, `piste ${part}`);
  await click('[data-view-id="music"]');
  await appears('[data-name="Pluie fine"]', 'pistes indexées');
  await until('return document.querySelectorAll("#songs li.song").length === 3', 'trois pistes');
  check('pistes par artiste, album, titre', JSON.stringify(await rows('#songs')) === JSON.stringify(['Le canal', 'Matin calme', 'Pluie fine']), await rows('#songs'));
  check('Capsule au repos sans lecture', (await js('return document.querySelector("#capsule").dataset.role')) === 'idle');
  await click('#play-all');
  await playing('playing');
  await title('Le canal');
  check('artiste et album affichés', (await text('#dock-artist')) === 'Ada Lune · Aurores', await text('#dock-artist'));
  await until('return !!document.querySelector("#capsule .cover-mini img")?.naturalWidth', 'pochette du dossier');
  await sleep(1600);
  check('progression', (await text('#dock-time')) !== '0:00', await text('#dock-time'));
  await click('#player-toggle');
  await playing('paused');
  await click('#player-toggle');
  await playing('playing');
  await js('const s = document.querySelector("#seek"); s.value = "500"; s.dispatchEvent(new Event("change"))');
  await says('#dock-time', '0:1', 'navigation dans la piste');
  await click('#player-next');
  await title('Matin calme');
  await click('#player-previous');
  await title('Le canal');
  await click('#tab-now');
  await appears('#repeat', 'commandes de lecture');
  await click('#repeat');
  await until('return document.querySelector("#repeat")?.dataset.mode === "all"', 'répéter tout');
  await click('#loop');
  await until('return document.querySelector("#loop")?.dataset.tip === "Répéter la piste" && document.querySelector("#repeat").dataset.mode === "one"', 'boucle depuis la Capsule');
  await click('#loop');
  await click('#loop');
  await until('return document.querySelector("#repeat")?.dataset.mode === "all"', 'boucle sur la liste');
  await click('#shuffle');
  await until('return document.querySelector("#shuffle")?.getAttribute("aria-pressed") === "true"', 'aléatoire');
  await click('#shuffle');
  await until('return document.querySelector("#shuffle")?.dataset.tip.includes("moins écoutées")', 'les moins écoutées d’abord');
  await click('#shuffle');
  await until('return document.querySelector("#shuffle")?.dataset.tip === "Favoris uniquement"', 'favoris uniquement');
  await says('#banner', 'Aucune musique n’est en favori', 'aucun favori signalé');
  await click('#shuffle');
  await until('return document.querySelector("#shuffle")?.getAttribute("aria-pressed") === "false"', 'aléatoire coupé');
  // Volume : barre verticale de la Capsule, remplie jusqu’à la boule.
  check('barre de volume cachée au repos', (await js('return getComputedStyle(document.querySelector(".volume-panel")).visibility')) === 'hidden');
  await js('const v = document.querySelector("#volume"); v.value = "0.4"; v.dispatchEvent(new Event("input", { bubbles: true })); v.dispatchEvent(new Event("change", { bubbles: true }))');
  await sleep(1200);
  const level = await js('const v = document.querySelector("#volume"); return [v.value, v.style.getPropertyValue("--fill"), v.getAttribute("aria-orientation")].join()');
  check('volume réglé et rempli', level === '0.4,0.4,vertical', level);
  check('progression remplie', (await js('const s = document.querySelector("#seek"); return Math.abs(Number(s.style.getPropertyValue("--fill")) - Number(s.value) / 1000) < 0.002')));
  await shot('musique');
  await click('[data-view-id="home"]');
  check('lecture visible sur les autres écrans', (await js('return document.querySelector("#capsule").dataset.role')) === 'playback');
  await click('#player-queue');
  await until('return document.querySelectorAll("#queue li.song").length === 3', 'liste de lecture');
  await click('#queue-play-2');
  await title('Pluie fine');
  await title('Le canal'); // piste de 2 s terminée : répétition de la liste
  await shot('lecture-en-cours');
  // File d’attente et priorité : elles passent avant la suite, puis la liste reprend.
  await click('[data-view-id="music"]');
  await click('#tab-songs');
  await appears('#songs [data-name="Pluie fine"]', 'pistes');
  check('un disque par piste, un spectre sur la piste en cours', (await count('#songs .disc')) === 3 && (await count('#songs .is-current .spectrum')) === 1, `${await count('#songs .disc')} ${await count('#songs .is-current .spectrum')}`);
  const act = (name, id) => js('document.querySelector(`#songs [data-name="${arguments[0]}"] [id^=${arguments[1]}-]`).click()', name, id);
  await act('Pluie fine', 'enqueue');
  await says('#banner', 'file d’attente', 'piste en attente');
  await act('Matin calme', 'priority');
  await until('return !!document.querySelector(\'#songs [data-name="Matin calme"] .badge\')', 'priorité affichée');
  await click('#player-queue');
  await until('return document.querySelectorAll("#waiting li.song").length === 2', 'file d’attente affichée');
  check('prioritaire en tête de la file', JSON.stringify(await rows('#waiting')) === JSON.stringify(['Matin calme', 'Pluie fine']), await rows('#waiting'));
  await shot('file-attente');
  await click('#player-next');
  await title('Matin calme');
  await click('#player-next');
  await title('Pluie fine');
  await title('Matin calme'); // la file est finie : la liste reprend après « Le canal »
  await click('#queue-choice [data-value="list"]');
  await until('return document.querySelectorAll("#queue li.song").length === 3', 'liste de lecture revenue');
  // Lire d’un clic sur la ligne.
  await click('#tab-songs');
  await appears('#songs [data-name="Matin calme"]', 'pistes');
  await click('#songs [data-name="Le canal"] .artist');
  await title('Le canal');
  await playing('playing');
  await until('return document.querySelector("#songs .is-current")?.dataset.name === "Le canal"', 'ligne en cours');
  await click('#songs [data-name="Le canal"] .artist');
  await playing('paused'); // un clic sur la piste en cours la met en pause
  await click('#songs [data-name="Le canal"] .song-title');
  await playing('playing');
  await rightClick('#songs [data-name="Pluie fine"]');
  check('clic droit sur une piste', (await menuItems()).join() === 'play,enqueue,priority,playlist,excerpt,favorite,artwork,sheet,share,move,delete', await menuItems());
  // Pochette choisie : gardée dans Omnivia, le fichier ne change pas.
  writeFileSync(join(root, 'ailleurs', 'venu.png'), png(50));
  const track = readFileSync(join(root, 'Musique', 'court.wav'));
  await click('#menu-artwork');
  await until('return !!document.querySelector(\'#songs [data-name="Pluie fine"] .disc img\')?.naturalWidth', 'pochette sur le disque');
  check('fichier musical inchangé par la pochette', readFileSync(join(root, 'Musique', 'court.wav')).equals(track));
  // Extrait : la musique se met en pause, puis reprend.
  await act('Pluie fine', 'excerpt');
  await until('return document.querySelector("#capsule")?.dataset.state === "paused" || document.querySelector("#banner").textContent.includes("extrait")', 'extrait lancé');
  await sleep(500);
  // Arrêté à la main s’il joue encore ; illisible ici, il s’est déjà refermé.
  await js('document.querySelector(\'#songs [id^=excerpt-][aria-pressed="true"]\')?.click()');
  await playing('playing');
  check('la musique reprend après l’extrait', (await count('#songs [id^=excerpt-][aria-pressed="true"]')) === 0);
  await click('#tab-now');
  await until('return document.querySelectorAll("#queue li.song").length === 3', 'liste');
  await click('#queue-remove-2');
  await until('return document.querySelectorAll("#queue li.song").length === 2', 'piste retirée de la liste');
  await click('#player-stop');
  await playing('stopped');
  check('arrêt à zéro', (await text('#dock-time')) === '0:00');

  // Playlists.
  await click('#tab-playlists');
  await appears('#playlist-name', 'onglet playlists');
  await type('#playlist-name', 'Route <b>');
  await click('#create');
  await says('#playlist-title', 'Route <b>0 piste', 'playlist créée');
  await type('#playlist-name', 'route <b>');
  await click('#create');
  await says('#banner', 'porte déjà ce nom', 'doublon de nom refusé');
  await click('#tab-songs');
  for (const name of ['Le canal', 'Matin calme', 'Pluie fine']) {
    await appears(`#songs [data-name="${name}"]`, name);
    await js('document.querySelector(`#songs [data-name="${arguments[0]}"] [id^=add-]`).click()', name);
    await appears('#choose-playlist [data-playlist]', 'choix de playlist');
    await click('#choose-playlist [data-playlist]');
    await says('#banner', 'Ajoutée', 'ajout');
    await js('document.querySelector("#banner").replaceChildren()');
  }
  await click('#tab-playlists');
  await until('return document.querySelectorAll("#playlist li.song").length === 3', 'trois lignes');
  await click('#up-2');
  await until('return [...document.querySelectorAll("#playlist li.song")][1]?.dataset.name === "Pluie fine"', 'piste montée');
  await click('#down-0');
  await until('return [...document.querySelectorAll("#playlist li.song")][0]?.dataset.name === "Pluie fine"', 'piste descendue');
  await click('#remove-2');
  await until('return document.querySelectorAll("#playlist li.song").length === 2', 'piste retirée');
  await click('#rename');
  await type('#rename-to', 'Calme');
  await click('#rename-save');
  await says('#playlist-title', 'Calme2 piste', 'playlist renommée');
  await click('#play-playlist');
  await title('Pluie fine');
  await shot('playlists');
  await click('#tab-now');
  await appears('#repeat', 'commandes de lecture');
  await click('#repeat');
  await click('#repeat'); // « une piste », gardé pour la playlist
  await until('return document.querySelector("#repeat")?.dataset.mode === "one"', 'répéter la piste');
  await click('#player-stop');
  check('aucun balisage injecté dans les playlists', (await count('#view :is(b, h2, span) b')) === 0);
  check('aucune erreur dans le lecteur', (await js('return errors.length')) === 0, await js('return errors.join(" | ")'));
  await close();

  // Relance : playlist, ordre et préférences retrouvés.
  await sleep(500);
  await open();
  await click('[data-view-id="music"]');
  await click('#tab-playlists');
  await until('return document.querySelectorAll("#playlist li.song").length === 2', 'playlist retrouvée');
  check('ordre conservé', JSON.stringify(await rows('#playlist')) === JSON.stringify(['Pluie fine', 'Le canal']), await rows('#playlist'));
  await click('#play-playlist');
  await playing('playing');
  await click('#tab-now');
  await until('return document.querySelector("#repeat")?.dataset.mode === "one"', 'préférence retrouvée');
  await click('#player-stop');
  await click('#tab-playlists');
  await appears('#delete', 'retour aux playlists');
  await click('#delete');
  await click('#confirm-ok');
  await appears('#playlist-name', 'playlist supprimée');
  await until('return !document.querySelector("#playlist")', 'plus de playlist');
  // Sans playlist, « Ajouter à une playlist » propose d’en créer une.
  await click('#tab-songs');
  await appears('#songs [data-name="Le canal"]', 'pistes');
  await js('document.querySelector(\'#songs [data-name="Le canal"] [id^=add-]\').click()');
  await appears('#new-playlist', 'fenêtre de création');
  check('rien d’autre à choisir', (await count('#choose-playlist')) === 0);
  await type('#new-playlist', 'Première');
  await shot('premiere-playlist');
  await click('#create-and-add');
  await says('#banner', 'Première', 'playlist créée avec la piste');
  await click('#tab-playlists');
  await until('return document.querySelectorAll("#playlist li.song").length === 1', 'piste dans la nouvelle playlist');
  await click('#playlist-cover');
  await appears('#playlist-cover-remove', 'pochette de playlist');
  await until('return !!document.querySelector(".cover-large img")?.naturalWidth', 'pochette affichée');
  await click('#playlist-cover-remove');
  await until('return !document.querySelector("#playlist-cover-remove")', 'pochette retirée');
  check('fichiers intacts', existsSync(join(root, 'Musique', 'court.wav')) && existsSync(join(root, 'Musique', 'Aurores', 'un.wav')));
  await close();

  // --- Retouche, gestion des fichiers, partage et impression ---
  media('Retouche/photo.png', png(10));
  media('Retouche/autre.png', png(20));
  media('Cible/photo.png', png(30));
  writeFileSync(join(root, 'ailleurs', 'venu.png'), png(50));
  writeFileSync(join(root, 'partage', 'localsend'), '');
  const original = readFileSync(file('Retouche/photo.png'));
  await sleep(500);
  await open();
  await click('[data-view-id="albums"]');
  await openFirst(join(root, 'Images'));
  await openFirst('Retouche');
  await appears('[data-name="photo.png"]', 'album à retoucher');
  const sheet = async (name) => {
    await click('[data-view-id="images"]');
    await appears('#library', 'bibliothèque');
    // La vue Albums rouvre le dossier où on l’avait laissée.
    await click('[data-view-id="albums"]');
    await appears(`[data-name="${name}"]`, name);
  };
  await sheet('photo.png');
  const openSheet = async (name) => {
    await click(`[data-name="${name}"]`);
    await appears('#open-sheet', 'visionneuse ouverte');
    await click('#open-sheet');
    await appears('#file-actions', 'fiche');
  };
  await openSheet('photo.png');
  await shot('fiche-actions');

  // Retouche : une copie, l’original intact.
  await click('#edit');
  await appears('#crop-frame[data-shown]', 'aperçu de retouche');
  await until('return document.querySelector("#edit-image").naturalWidth === 40', 'aperçu à la taille de l’image');
  await click('#turn-right');
  await until('return document.querySelector("#edit-image").naturalWidth === 30', 'rotation visible');
  await click('[data-ratio="1:1"]');
  check('recadrage proposé à la bonne taille', (await js('return document.querySelector("#resize-width").value + "x" + document.querySelector("#resize-height").value')) === '30x30');
  await js('const s = document.querySelector("#edit-brightness"); s.value = "40"; s.dispatchEvent(new Event("input"))');
  await type('#edit-name', 'photo carrée');
  await shot('retouche');
  await click('#edit-save');
  await says('#banner', 'photo carrée.png', 'copie enregistrée');
  check('original intact après retouche', readFileSync(file('Retouche/photo.png')).equals(original));
  const copy = readFileSync(file('Retouche/photo carrée.png'));
  check('copie recadrée', copy.readUInt32BE(16) === 30 && copy.readUInt32BE(20) === 30);
  await click('#edit-save');
  await says('#banner', 'déjà ce nom', 'nom de copie déjà pris');
  await click('#reset');
  await until('return document.querySelector("#edit-image").naturalWidth === 40', 'retour à l’original');
  await click('#back');

  // Impression.
  await appears('#print', 'fiche retrouvée');
  await click('#print');
  await appears('#sheet .sheet-area', 'aperçu d’impression');
  check('paysage proposé pour une image large', (await attr('#sheet', 'data-page')) === '297x210', await attr('#sheet', 'data-page'));
  await click('#portrait');
  await until('return document.querySelector("#sheet").dataset.page === "210x297"', 'portrait');
  const ratio = await js('const r = document.querySelector("#sheet").getBoundingClientRect(); return r.width / r.height');
  check('feuille aux bonnes proportions', Math.abs(ratio - 210 / 297) < 0.02, ratio);
  await type('#copies', '2');
  await shot('impression');
  await click('#print-send');
  await says('#print-status', 'file d’impression', 'envoi à la file');
  check('réglages transmis à l’imprimante', readFileSync(join(root, 'impression', 'impression.txt'), 'utf8') === 'Imprimante d’essai copies=2 papier=9 paysage=false image=40x30');
  await type('#copies', '0');
  await click('#print-send');
  await says('#print-status', 'de 1 à 99', 'copies refusées');
  await js('const s = document.querySelector("#printer"); s.value = "Imprimante éteinte"; s.dispatchEvent(new Event("change"))');
  await until('return document.querySelector("#print-send").disabled', 'imprimante hors ligne');
  check('imprimante hors ligne signalée', (await text('#print-status')).includes('hors ligne'));
  await click('#back');

  // Partage : confié, jamais annoncé envoyé.
  await appears('#share', 'fiche retrouvée');
  await click('#share');
  await appears('#share-localsend', 'boîte de partage');
  await click('#share-localsend');
  await says('#share-status', 'LocalSend a été ouvert', 'LocalSend');
  await click('#share-gmail');
  await says('#share-status', 'Glissez', 'Gmail');
  await click('#share-windows');
  await says('#share-status', 'menu de partage', 'Windows');
  await shot('partage');
  const shared = readFileSync(join(root, 'partage', 'partages.txt'), 'utf8').trim().split('\n');
  check('trois envois confiés avec le fichier', shared.length === 3 && shared.every((line) => line.endsWith('photo.png')) && shared[1].startsWith('https://mail.google.com/'), shared);
  check('aucun envoi annoncé réussi', !(await text('#dialog')).includes('envoyé avec succès'));
  await click('#dialog .modal-actions button');

  // Déplacement avec conflit, puis retrait de l’album.
  await click('#move');
  await appears('#folders [data-name="Cible"]', 'choix de l’album');
  await click('#folders [data-name="Cible"]');
  await click('#move-confirm');
  await appears('#move-name', 'conflit signalé');
  await shot('deplacer');
  check('rien n’a bougé au conflit', existsSync(file('Retouche/photo.png')) && readFileSync(file('Cible/photo.png')).equals(png(30)));
  await click('#move-confirm');
  await says('#banner', '1 fichier déplacé', 'déplacement');
  check('déplacé sous le nouveau nom, sans écraser', existsSync(file('Cible/photo 2.png')) && !existsSync(file('Retouche/photo.png')) && readFileSync(file('Cible/photo.png')).equals(png(30)));
  await appears('#delete', 'fiche après déplacement');
  await click('#delete');
  await appears('#remove-from-album', 'deux choix');
  await shot('supprimer');
  await click('#remove-from-album');
  await says('#banner', 'déplacé', 'retrait de l’album');
  check('remonté à la racine', existsSync(file('photo 2.png')));
  await appears('#delete', 'fiche à la racine');
  await click('#delete');
  await appears('#remove-from-album', 'choix à la racine');
  check('retrait grisé à la racine', await js('return document.querySelector("#remove-from-album").disabled'));
  await click('#trash-file');
  await says('#banner', 'Corbeille', 'envoi à la Corbeille');
  check('fichier dans la Corbeille, récupérable', existsSync(join(root, 'corbeille', 'photo 2.png')) && !existsSync(file('photo 2.png')));

  // Sélection multiple et ajout d’un fichier venu d’ailleurs.
  await sheet('autre.png');
  await click('#add-files');
  await appears('#add-confirm', 'confirmation d’ajout');
  await click('#add-confirm');
  await appears('[data-name="venu.png"]', 'fichier ajouté à l’album');
  check('déplacé dans l’album', existsSync(file('Retouche/venu.png')) && !existsSync(join(root, 'ailleurs', 'venu.png')));
  // Une sélection annulée aussitôt rend la Capsule à la lecture en cours.
  await js('document.querySelector("#select").click(); const wait = setInterval(() => { const cancel = document.querySelector("#select-cancel"); if (cancel) { clearInterval(wait); cancel.click(); } }, 5)');
  await sleep(1200);
  check('sélection annulée aussitôt', await js('return !document.querySelector("#selection") && !!document.querySelector("#player-toggle") && !!document.querySelector("#select")'));
  await click('#select');
  await click('[data-name="autre.png"]');
  await click('[data-name="venu.png"]');
  check('deux sélectionnés', (await text('#selection')).includes('2 fichiers'), await text('#selection'));
  await shot('selection');
  await click('#select-delete');
  await click('#trash-file');
  await says('#banner', '2 fichiers envoyés', 'suppression groupée');
  check('les deux dans la Corbeille', ['autre.png', 'venu.png'].every((name) => existsSync(join(root, 'corbeille', name))));
  check('aucun balisage ni erreur dans les nouveaux écrans', (await js('return errors.length')) === 0, await js('return errors.join(" | ")'));
  await close();

  // « Ouvrir avec » : un fichier hors bibliothèque s’affiche sans y entrer ; un second rejoint la même fenêtre.
  writeFileSync(join(root, 'ailleurs', 'dehors.png'), png(120));
  writeFileSync(join(root, 'ailleurs', 'air.wav'), wav(20, 'Venu d’ailleurs', 'Inconnu', 'Rien'));
  await sleep(500);
  await open([join(root, 'ailleurs', 'dehors.png')]);
  await appears('#viewer', 'fichier ouvert au démarrage');
  await until(shownImage, 'image hors bibliothèque affichée');
  check('ouvert sans entrer dans la bibliothèque', (await text('#viewer-name')).includes('dehors.png') && (await text('#info')).includes('ne fait pas partie') && (await count('#delete, #favorite, #open-sheet')) === 0, await text('#info'));
  await shot('ouvrir-avec');
  const second = spawn(app, [join(root, 'ailleurs', 'air.wav')], { env, stdio: 'ignore' });
  await title('Venu d’ailleurs');
  await playing('playing');
  second.kill();
  await click('[data-view-id="images"]');
  await appears('#library', 'bibliothèque');
  check('bibliothèque inchangée', (await count('#library [data-name="dehors.png"]')) === 0);
  await close();

  // Fermeture de la fenêtre : avec puis sans musique (programme lancé sans WebDriver).
  const background = async (name, extra) => {
    const report = join(root, `${name}.json`);
    const child = spawn(app, [], { env: { ...env, ...extra, OMNIVIA_SELFTEST: report }, stdio: 'ignore' });
    const code = await new Promise((done) => { const limit = setTimeout(() => { child.kill(); done('délai'); }, 30000); child.on('exit', (c) => { clearTimeout(limit); done(c); }); });
    return { code, report: existsSync(report) ? JSON.parse(readFileSync(report)) : null };
  };
  await sleep(500);
  const live = await background('avec', {});
  check('la lecture continue fenêtre fermée', live.report?.window_closed === true && live.report.state === 'playing', JSON.stringify(live));
  const idle = await background('sans', { OMNIVIA_SELFTEST_IDLE: '1' });
  check('sans musique, fermer quitte', idle.code === 0 && idle.report === null, JSON.stringify(idle));
  await open();
  await click('[data-view-id="settings"]');
  check('ouverture à la connexion refusée hors de Windows', (await js('return document.querySelector("#startup").disabled')) === true);
  check('formats annoncés', (await count('#formats .formats li')) === 42, await count('#formats .formats li'));
  await click('#license');
  await until('return document.querySelector(".license")?.textContent.includes("Omnivia")', 'contrat de licence');
  await click('#license-close');
  await click('#keep-running');
  await click('#start-minimized');
  await close();
  await sleep(500);
  const kept2 = await background('garde', { OMNIVIA_SELFTEST_IDLE: '1' });
  check('en arrière-plan, fermer la fenêtre ne quitte pas', kept2.report?.window_closed === true, JSON.stringify(kept2));

  // Base endommagée : message clair, fichier conservé.
  rmSync(join(root, 'data'), { recursive: true });
  mkdirSync(join(root, 'data'));
  writeFileSync(join(root, 'data', 'omnivia.sqlite'), 'x'.repeat(4096));
  await sleep(500);
  ({ sessionId: session } = await call('POST', '/session', { capabilities: { alwaysMatch: { 'tauri:options': { application: app } } } }));
  await appears('#view .fault[data-fault=corrupted]', 'page d’erreur');
  check('base endommagée signalée', (await text('#view')).includes('endommagée') && (await text('#view')).includes('Que faire'), await text('#view'));
  check('base endommagée conservée', existsSync(join(root, 'data', 'omnivia.sqlite')));
  await shot('erreur-base');
  // Repartir d’une base neuve : l’ancienne est gardée, l’application se ferme.
  await click('#fresh-database');
  await appears('#confirm-ok', 'confirmation de la mise de côté');
  await shot('base-de-cote');
  await click('#confirm-ok').catch(() => {});
  await sleep(2000);
  const kept = readdirSync(join(root, 'data')).filter((name) => name.startsWith('omnivia.endommagee-'));
  check('base endommagée renommée et conservée', kept.length === 1 && readFileSync(join(root, 'data', kept[0]), 'utf8') === 'x'.repeat(4096), readdirSync(join(root, 'data')));
  await close().catch(() => {});
  await sleep(1000);
  await open();
  check('base neuve au démarrage suivant', (await text('#view')).includes('3 actifs sur 3'), await text('#view'));
  await close();
} catch (error) {
  check('déroulement', false, error.message);
} finally {
  driver.kill();
  // Le moteur web peut encore écrire son cache : un nettoyage raté n’est pas un échec d’essai.
  try { rmSync(root, { recursive: true, force: true, maxRetries: 10, retryDelay: 200 }); } catch (error) { console.log(`Dossier d’essai non effacé : ${error.code}`); }
}
process.exit(failures.length ? 1 : 0);
