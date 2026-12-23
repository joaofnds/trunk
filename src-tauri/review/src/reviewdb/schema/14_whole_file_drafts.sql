-- A draft written for a whole-file comment. Its anchor is the same as a
-- selection of every line, so only this tells the two drafts apart.

ALTER TABLE drafts ADD COLUMN whole_file INTEGER NOT NULL DEFAULT 0;
