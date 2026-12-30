-- Étape 03 : analyse, synchronisation et exclusions.

ALTER TABLE files ADD COLUMN extension TEXT NOT NULL DEFAULT '';
ALTER TABLE files ADD COLUMN media TEXT NOT NULL DEFAULT 'image';
ALTER TABLE files ADD COLUMN created_at INTEGER;
-- Numéro de l'analyse qui a constaté la disparition (retrait à l'analyse suivante).
ALTER TABLE files ADD COLUMN missing_run INTEGER;
ALTER TABLE contents ADD COLUMN orientation INTEGER;

CREATE INDEX files_identity ON files (ntfs_id);
CREATE INDEX files_state ON files (state);
CREATE INDEX files_pending ON files (id) WHERE content_id IS NULL AND state = 'present';
