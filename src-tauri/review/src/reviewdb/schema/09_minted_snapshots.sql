-- Trunk's own record of the snapshots it minted, which is what makes an oid a
-- snapshot.
--
-- A commit's author cannot answer that: git lets any commit claim the author a
-- snapshot carries. `snapshot_pins` cannot either, since a thread on any commit
-- writes a row there and the sweep deletes rows the pin repair still needs.
-- `minted_snapshots` is never deleted, and nothing writes it but the mint path
-- and this migration. The migration copies in the pointers in
-- `repo_snapshots`, which only the mint path ever wrote, so they are the mint
-- record a v8 build kept.
--
-- Stores from before this version minted snapshots with no record of them.
-- `legacy_snapshot_candidates` freezes, once, every oid a thread or draft named
-- when the store migrated, and nothing writes it again. Only an oid in it is
-- still judged by the snapshot author, so a commit fetched after the upgrade
-- can never be taken for a snapshot, while a thread on an old snapshot keeps
-- its stale marker.

CREATE TABLE minted_snapshots (
    repo_path TEXT NOT NULL,
    oid       TEXT NOT NULL,
    PRIMARY KEY (repo_path, oid)
);

CREATE TABLE legacy_snapshot_candidates (
    repo_path TEXT NOT NULL,
    oid       TEXT NOT NULL,
    PRIMARY KEY (repo_path, oid)
);

INSERT INTO legacy_snapshot_candidates (repo_path, oid)
SELECT r.repo_path, t.commit_oid
FROM threads t JOIN reviews r ON r.id = t.review_id
WHERE t.commit_oid IS NOT NULL
UNION
SELECT repo_path, commit_oid FROM drafts WHERE commit_oid IS NOT NULL;

INSERT INTO minted_snapshots (repo_path, oid)
SELECT repo_path, working_tree_snapshot FROM repo_snapshots
WHERE working_tree_snapshot IS NOT NULL
UNION
SELECT repo_path, index_snapshot FROM repo_snapshots WHERE index_snapshot IS NOT NULL;
