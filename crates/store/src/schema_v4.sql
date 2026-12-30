-- Étape 05 : où reprendre une vidéo. Rattaché au contenu, comme les saisies.
CREATE TABLE playback (
    hash        BLOB PRIMARY KEY,
    position_ms INTEGER NOT NULL
);
