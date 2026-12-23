-- The commit's subject line, stored at add time so the doc renders with no
-- repository open and a gc'd snapshot commit keeps its label. Rows
-- from before v3 carry '' and render as "(no subject)".

ALTER TABLE review_commits ADD COLUMN subject TEXT NOT NULL DEFAULT '';
