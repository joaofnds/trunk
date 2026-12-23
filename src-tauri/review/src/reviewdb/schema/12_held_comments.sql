-- A comment the user holds back from the agent until they send the batch. It
-- replaces the review-wide `published` latch, so a review is published once
-- any of its threads is sent. Everything in a review that was not yet
-- published becomes held, so nothing the user never sent reaches the agent.

ALTER TABLE threads ADD COLUMN pending INTEGER NOT NULL DEFAULT 0;
ALTER TABLE replies ADD COLUMN pending INTEGER NOT NULL DEFAULT 0;

UPDATE threads SET pending = 1
WHERE review_id IN (SELECT id FROM reviews WHERE published = 0);

UPDATE replies SET pending = 1
WHERE thread_id IN (SELECT id FROM threads WHERE pending = 1);

ALTER TABLE reviews DROP COLUMN published;
