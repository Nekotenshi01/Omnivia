-- Étape 04 : informations saisies, doublons et dates.

-- Rattachées au contenu (empreinte) : elles valent pour toutes ses copies et
-- ne disparaissent pas avec l'index.
CREATE TABLE annotations (
    hash        BLOB PRIMARY KEY,
    title       TEXT,
    author      TEXT,
    description TEXT,
    comment     TEXT,
    date        TEXT
);

-- Décision de l'utilisateur sur un groupe de doublons.
CREATE TABLE duplicate_decisions (
    hash     BLOB PRIMARY KEY,
    decision TEXT    NOT NULL CHECK (decision IN ('kept', 'ignored')),
    copies   INTEGER NOT NULL
);

-- Empreinte d'avant une modification, pour que les saisies suivent le fichier.
ALTER TABLE files ADD COLUMN previous_hash BLOB;

-- Les contenus sont relus une fois : les dates XMP et IPTC sont désormais prises.
UPDATE files SET content_id = NULL;
DELETE FROM contents;
