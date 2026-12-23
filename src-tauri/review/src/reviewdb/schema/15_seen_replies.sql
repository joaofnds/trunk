-- Whether the app has shown the user a reply, which is what makes its thread
-- unread. Nothing records which earlier replies the user read, so every reply
-- already stored counts as seen rather than flagging every past answer at once.
-- The default stays 0 so an insert that forgets the column raises the signal
-- instead of hiding it.

ALTER TABLE replies ADD COLUMN seen INTEGER NOT NULL DEFAULT 0;

UPDATE replies SET seen = 1;
