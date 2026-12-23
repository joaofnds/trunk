-- A thread's history, one row per state change (`reviewdb::history`). Rows
-- order by their write time, which the app and the CLI read off this one
-- host's clock; the order only decides where the card draws a change among
-- the replies, so a clock step back can misplace a row and nothing else.

CREATE TABLE thread_history (
    thread_id  TEXT    NOT NULL REFERENCES threads(id) ON DELETE CASCADE,
    state      TEXT    NOT NULL,
    channel    TEXT    NOT NULL CHECK (channel IN ('human', 'agent')),
    commit_oid TEXT,
    created_at INTEGER NOT NULL
);

CREATE INDEX thread_history_by_thread ON thread_history(thread_id, created_at);
