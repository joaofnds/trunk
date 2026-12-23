-- A thread about a whole file rather than a range of its lines. Its line
-- columns still span the file, which is what the content pin of a current-file
-- thread needs to go stale on any edit.

ALTER TABLE threads ADD COLUMN whole_file INTEGER NOT NULL DEFAULT 0;
