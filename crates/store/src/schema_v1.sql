-- Schéma initial (docs/ARCHITECTURE.md §3). Le disque fait foi ; la base est un index,
-- sauf les choix de l'utilisateur : réglages, emplacements, exclusions, couvertures, favoris.

CREATE TABLE settings (
    key   TEXT PRIMARY KEY,
    value TEXT NOT NULL
);

-- Emplacements analysés. `path` conserve le chemin sans perte, `path_key` sert aux comparaisons.
CREATE TABLE roots (
    id       INTEGER PRIMARY KEY,
    origin   TEXT    NOT NULL CHECK (origin IN ('pictures', 'videos', 'music', 'custom')),
    path     BLOB    NOT NULL,
    path_key TEXT    NOT NULL UNIQUE,
    display  TEXT    NOT NULL,
    enabled  INTEGER NOT NULL DEFAULT 1,
    added_at INTEGER NOT NULL DEFAULT (unixepoch())
);
CREATE UNIQUE INDEX roots_known ON roots (origin) WHERE origin <> 'custom';

CREATE TABLE exclusions (
    id      INTEGER PRIMARY KEY,
    kind    TEXT NOT NULL CHECK (kind IN ('folder', 'name', 'extension')),
    value   TEXT NOT NULL,
    UNIQUE (kind, value)
);

-- Les albums sont les dossiers physiques.
CREATE TABLE folders (
    id        INTEGER PRIMARY KEY,
    root_id   INTEGER NOT NULL REFERENCES roots (id) ON DELETE CASCADE,
    parent_id INTEGER REFERENCES folders (id) ON DELETE CASCADE,
    name      TEXT    NOT NULL,
    rel_path  BLOB    NOT NULL,
    state     TEXT    NOT NULL DEFAULT 'present',
    UNIQUE (root_id, rel_path)
);
CREATE INDEX folders_parent ON folders (parent_id);

-- Un contenu = des octets identiques, identifiés par leur empreinte.
CREATE TABLE contents (
    id            INTEGER PRIMARY KEY,
    hash          BLOB    NOT NULL UNIQUE,
    size          INTEGER NOT NULL,
    media         TEXT    NOT NULL CHECK (media IN ('image', 'video', 'audio')),
    width         INTEGER,
    height        INTEGER,
    duration_ms   INTEGER,
    embedded_date TEXT,
    metadata      TEXT
);

-- Un fichier = un emplacement physique.
CREATE TABLE files (
    id            INTEGER PRIMARY KEY,
    folder_id     INTEGER NOT NULL REFERENCES folders (id) ON DELETE CASCADE,
    content_id    INTEGER REFERENCES contents (id) ON DELETE SET NULL,
    name          BLOB    NOT NULL,
    display_name  TEXT    NOT NULL,
    size          INTEGER NOT NULL,
    modified_at   INTEGER NOT NULL,
    ntfs_id       BLOB,
    filename_date TEXT,
    state         TEXT    NOT NULL DEFAULT 'present',
    error         TEXT,
    UNIQUE (folder_id, name)
);
CREATE INDEX files_content ON files (content_id);

CREATE TABLE folder_covers (
    folder_id INTEGER PRIMARY KEY REFERENCES folders (id) ON DELETE CASCADE,
    file_id   INTEGER NOT NULL REFERENCES files (id) ON DELETE CASCADE
);

-- Un favori marque un fichier ; ce n'est pas un album.
CREATE TABLE favorites (
    file_id  INTEGER PRIMARY KEY REFERENCES files (id) ON DELETE CASCADE,
    added_at INTEGER NOT NULL DEFAULT (unixepoch())
);

CREATE TABLE recents (
    file_id   INTEGER PRIMARY KEY REFERENCES files (id) ON DELETE CASCADE,
    opened_at INTEGER NOT NULL DEFAULT (unixepoch())
);

-- Journal de reprise des opérations sur les fichiers.
CREATE TABLE operations (
    id         INTEGER PRIMARY KEY,
    kind       TEXT    NOT NULL,
    source     BLOB    NOT NULL,
    target     BLOB,
    state      TEXT    NOT NULL,
    created_at INTEGER NOT NULL DEFAULT (unixepoch())
);
