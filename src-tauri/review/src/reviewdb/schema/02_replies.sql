CREATE TABLE replies (
    id         TEXT PRIMARY KEY,
    thread_id  TEXT    NOT NULL REFERENCES threads(id) ON DELETE CASCADE,
    body       TEXT    NOT NULL,
    channel    TEXT    NOT NULL CHECK (channel IN ('human', 'agent')),
    created_at INTEGER NOT NULL,
    updated_at INTEGER NOT NULL
);

CREATE INDEX replies_by_thread ON replies(thread_id, created_at);
