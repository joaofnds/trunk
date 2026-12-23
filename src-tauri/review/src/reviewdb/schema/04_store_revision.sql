-- `data_version` changes on every commit, the draft autosave's included.
-- `revision` changes only when something the window lists did.

CREATE TABLE store_meta (revision INTEGER NOT NULL);
INSERT INTO store_meta (revision) VALUES (0);
