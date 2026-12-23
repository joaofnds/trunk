-- A review the user put away. The agent reads only reviews that are not
-- archived, and the app lists them apart.

ALTER TABLE reviews ADD COLUMN archived INTEGER NOT NULL DEFAULT 0;
