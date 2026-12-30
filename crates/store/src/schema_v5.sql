-- Étape 06 : playlists. Ce ne sont pas des albums : elles ne touchent à aucun fichier.
CREATE TABLE playlists (
    id      INTEGER PRIMARY KEY,
    name    TEXT    NOT NULL UNIQUE COLLATE NOCASE,
    shuffle INTEGER NOT NULL DEFAULT 0,
    repeat  TEXT    NOT NULL DEFAULT 'off' CHECK (repeat IN ('off', 'all', 'one'))
);

-- Une piste est retrouvée par son contenu (renommage, déplacement), sinon par
-- son fichier et son nom (étiquettes modifiées).
CREATE TABLE playlist_items (
    id       INTEGER PRIMARY KEY,
    playlist INTEGER NOT NULL REFERENCES playlists (id) ON DELETE CASCADE,
    position INTEGER NOT NULL,
    hash     BLOB    NOT NULL,
    file     INTEGER NOT NULL,
    name     TEXT    NOT NULL
);
CREATE INDEX playlist_items_order ON playlist_items (playlist, position);
