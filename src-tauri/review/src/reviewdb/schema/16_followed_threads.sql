-- A thread following its commit through a rewrite. Each follow is a
-- row naming the commit and lines it left and the ones it reached. The first
-- row's `from` side is the commit the thread was written on, which every later
-- follow compares against, so following back onto it clears `code_changed`.

CREATE TABLE thread_follows (
    thread_id    TEXT    NOT NULL REFERENCES threads(id) ON DELETE CASCADE,
    from_oid     TEXT    NOT NULL,
    to_oid       TEXT    NOT NULL,
    from_start   INTEGER,
    from_end     INTEGER,
    to_start     INTEGER,
    to_end       INTEGER,
    code_changed INTEGER NOT NULL,
    created_at   INTEGER NOT NULL
);

CREATE INDEX thread_follows_by_thread ON thread_follows(thread_id, created_at);

ALTER TABLE threads ADD COLUMN code_changed INTEGER NOT NULL DEFAULT 0;
