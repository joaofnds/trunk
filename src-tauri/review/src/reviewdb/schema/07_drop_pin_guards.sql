-- `grants` and `pin_seq` exist only in stores an unreleased build wrote. Two
-- more of its columns stay on `snapshot_pins`, since dropping them takes a
-- table rebuild.

DROP TABLE IF EXISTS pin_seq;
