-- Étape 14 : fichiers retirés d'Omnivia, écoutes et pochettes choisies.

-- Un fichier retiré d'Omnivia reste sur le disque : c'est une exclusion de plus.
CREATE TABLE exclusions_v6 (
    id      INTEGER PRIMARY KEY,
    kind    TEXT NOT NULL CHECK (kind IN ('folder', 'file', 'name', 'extension')),
    value   TEXT NOT NULL,
    UNIQUE (kind, value)
);
INSERT INTO exclusions_v6 (id, kind, value) SELECT id, kind, value FROM exclusions;
DROP TABLE exclusions;
ALTER TABLE exclusions_v6 RENAME TO exclusions;

-- Rattachés au contenu, comme les saisies. Les fichiers ne sont pas modifiés.
CREATE TABLE plays (
    hash  BLOB PRIMARY KEY,
    count INTEGER NOT NULL
);
CREATE TABLE artworks (
    hash    BLOB PRIMARY KEY,
    image   BLOB NOT NULL,
    -- Millisecondes : renouvelle l'image affichée.
    changed INTEGER NOT NULL
);

-- `shuffle` valait 0 ou 1 ; 2 : des moins écoutées aux plus écoutées, 3 : favoris.
ALTER TABLE playlists ADD COLUMN cover BLOB;
ALTER TABLE playlists ADD COLUMN cover_changed INTEGER;
