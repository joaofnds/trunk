use super::*;
use git2::{Oid, Repository, Signature};
use tempfile::TempDir;

// ── In-process test-repo helper ──────────────────────────────────────────
// tempfile::TempDir + git2::Repository::init builds a known topology so the
// revwalk/validation helpers run against REAL commits (classical TDD: real
// collaborator, no mocks). The TempDir is returned alongside the repo so the
// caller keeps it alive for the test's duration (drop deletes the dir).

/// A deterministic signature so commits are reproducible (F.I.R.S.T.: no clock).
fn sig() -> Signature<'static> {
    Signature::new("Test", "test@example.com", &git2::Time::new(0, 0)).unwrap()
}

/// Commit a single empty-tree commit with the given parents, returning its OID.
fn commit(repo: &Repository, message: &str, parents: &[Oid]) -> Oid {
    let tree_oid = repo.treebuilder(None).unwrap().write().unwrap();
    let tree = repo.find_tree(tree_oid).unwrap();
    let parent_commits: Vec<_> = parents
        .iter()
        .map(|oid| repo.find_commit(*oid).unwrap())
        .collect();
    let parent_refs: Vec<&git2::Commit> = parent_commits.iter().collect();
    let s = sig();
    repo.commit(None, &s, &s, message, &tree, &parent_refs)
        .unwrap()
}

/// A linear chain A→B→C→D plus a merge commit M (side branch off B, merged
/// into the tip) so range walks can exercise both linear and merge topologies.
struct TestRepo {
    _dir: TempDir,
    repo: Repository,
    a: Oid, // root
    b: Oid,
    c: Oid,
    d: Oid,
    side: Oid,  // off B
    merge: Oid, // merge of D and side
}

fn make_repo() -> TestRepo {
    let dir = TempDir::new().unwrap();
    let repo = Repository::init(dir.path()).unwrap();
    let a = commit(&repo, "A (root)", &[]);
    let b = commit(&repo, "B", &[a]);
    let c = commit(&repo, "C", &[b]);
    let d = commit(&repo, "D", &[c]);
    let side = commit(&repo, "side off B", &[b]);
    let merge = commit(&repo, "merge", &[d, side]);
    TestRepo {
        _dir: dir,
        repo,
        a,
        b,
        c,
        d,
        side,
        merge,
    }
}

/// A second, unrelated repository with its own root — for the
/// unrelated-history rejection case (`merge_base` across these errors).
fn make_unrelated_repo() -> (TempDir, Repository, Oid) {
    let dir = TempDir::new().unwrap();
    let repo = Repository::init(dir.path()).unwrap();
    let root = commit(&repo, "unrelated root", &[]);
    (dir, repo, root)
}

// ── Task 1: Range walk + validation ──────────────────────────────────────

#[test]
fn seed_range_inclusive() {
    let t = make_repo();
    let oids = compute_range_oids(&t.repo, t.b, t.d).unwrap();
    // [B..D] inclusive: both endpoints present, plus C between them.
    assert!(oids.contains(&t.b.to_string()), "base B must be included");
    assert!(oids.contains(&t.d.to_string()), "tip D must be included");
    assert!(
        oids.contains(&t.c.to_string()),
        "intermediate C must be included"
    );
    assert!(
        !oids.contains(&t.a.to_string()),
        "A is below base, excluded"
    );
}

#[test]
fn seed_range_root_base() {
    let t = make_repo();
    // Root commit base: walk hides nothing, full ancestry through tip included.
    let oids = compute_range_oids(&t.repo, t.a, t.d).unwrap();
    for oid in [t.a, t.b, t.c, t.d] {
        assert!(
            oids.contains(&oid.to_string()),
            "root-base range must include {oid}"
        );
    }
}

#[test]
fn seed_range_base_eq_tip() {
    let t = make_repo();
    assert!(validate_range(&t.repo, t.c, t.c).is_ok());
    let oids = compute_range_oids(&t.repo, t.c, t.c).unwrap();
    assert_eq!(
        oids,
        vec![t.c.to_string()],
        "base==tip yields exactly {{base}}"
    );
}

#[test]
fn seed_range_rejects_non_ancestor() {
    let t = make_repo();
    // side is NOT an ancestor of D (it forks off B onto its own line).
    let err = validate_range(&t.repo, t.side, t.d).unwrap_err();
    assert_eq!(err.code, Code::BadRange);
}

#[test]
fn seed_range_rejects_unrelated() {
    let t = make_repo();
    let (_other_dir, _other_repo, other_root) = make_unrelated_repo();
    // other_root lives in a different repo, so it shares no history with D.
    let err = validate_range(&t.repo, other_root, t.d).unwrap_err();
    assert_eq!(err.code, Code::UnrelatedHistory);
}

#[test]
fn merge_commit_selectable() {
    let t = make_repo();
    // A merge commit can be the tip and appears in the computed range,
    // with no is_merge gate filtering it out.
    let oids = compute_range_oids(&t.repo, t.b, t.merge).unwrap();
    assert!(
        oids.contains(&t.merge.to_string()),
        "merge commit must be selectable as tip"
    );
    assert!(
        oids.contains(&t.side.to_string()),
        "merge brings in side branch"
    );
}

#[test]
fn seed_range_merge_base_excludes_side_branch() {
    let t = make_repo();
    // When the range BASE is a merge commit, [base..tip] includes
    // base but excludes ALL of base's ancestors — including the second-parent
    // side branch. Hiding only parent_id(0) once leaked the
    // side branch into the selection.
    let top = commit(&t.repo, "top of merge", &[t.merge]);
    let oids = compute_range_oids(&t.repo, t.merge, top).unwrap();
    assert!(oids.contains(&top.to_string()), "tip must be included");
    assert!(
        oids.contains(&t.merge.to_string()),
        "merge base must be included"
    );
    assert!(
        !oids.contains(&t.side.to_string()),
        "second-parent side branch must NOT leak when base is a merge"
    );
    assert!(
        !oids.contains(&t.d.to_string()),
        "first-parent ancestor must be excluded"
    );
}

// ── Graph-ordered intersection ────────────────────────────────────

/// A minimal `GraphCommit` for fixtures — only the fields `SessionCommit`
/// copies (oid, `short_oid`, summary) carry meaning; the rest are inert.
fn graph_commit(oid: &str, summary: &str) -> trunk_git::types::GraphCommit {
    trunk_git::types::GraphCommit {
        oid: oid.to_string(),
        short_oid: oid.chars().take(7).collect(),
        summary: summary.to_string(),
        body: None,
        author_name: String::new(),
        author_email: String::new(),
        author_timestamp: 0,
        parent_oids: vec![],
        column: 0,
        color_index: 0,
        edges: vec![],
        refs: vec![],
        is_head: false,
        is_merge: false,
        is_branch_tip: false,
        is_stash: false,
        in_head_chain: false,
        lane_ref: None,
    }
}

#[test]
fn list_session_commits_graph_order() {
    let t = make_repo();
    // Graph order: D, C, B (newest-first slice of the cached graph).
    let graph = trunk_git::types::GraphResult {
        commits: vec![
            graph_commit(&t.d.to_string(), "D"),
            graph_commit(&t.c.to_string(), "C"),
            graph_commit(&t.b.to_string(), "B"),
        ],
        max_columns: 1,
    };
    // Session set given in a DIFFERENT order, with a duplicate.
    let session = vec![
        t.b.to_string(),
        t.d.to_string(),
        t.b.to_string(), // dup — must collapse
    ];
    let out = intersect_graph_order(&session, &graph, &t.repo);
    let oids: Vec<String> = out.iter().map(|c| c.oid.clone()).collect();
    // Re-imposed graph order (D before B), deduped, C excluded (not selected).
    assert_eq!(oids, vec![t.d.to_string(), t.b.to_string()]);
    assert_eq!(out[0].summary, "D");
}

#[test]
fn a_session_commit_carries_the_lane_the_graph_drew_it_on() {
    let t = make_repo();
    let main = trunk_git::types::RefLabel {
        name: "main".to_string(),
        short_name: "main".to_string(),
        ref_type: trunk_git::types::RefType::LocalBranch,
        is_head: true,
        color_index: 3,
    };
    let mut d = graph_commit(&t.d.to_string(), "D");
    d.color_index = 3;
    d.author_timestamp = 1_700_000_000;
    d.lane_ref = Some(main);
    let graph = trunk_git::types::GraphResult {
        commits: vec![d],
        max_columns: 1,
    };

    let out = intersect_graph_order(&[t.d.to_string()], &graph, &t.repo);

    let lane = out[0].lane_ref.as_ref().expect("the graph named this lane");
    assert_eq!(
        (lane.name.as_str(), lane.is_head, out[0].color_index),
        ("main", true, Some(3))
    );
    assert_eq!(out[0].author_timestamp, Some(1_700_000_000));
    assert!(out[0].exists);
}

#[test]
fn a_session_commit_the_graph_lacks_has_no_lane() {
    let t = make_repo();
    let graph = trunk_git::types::GraphResult {
        commits: vec![],
        max_columns: 1,
    };
    let bogus = "0".repeat(40);

    let out = intersect_graph_order(&[t.a.to_string(), bogus], &graph, &t.repo);

    assert!(
        out.iter()
            .all(|c| c.lane_ref.is_none() && c.color_index.is_none())
    );
    assert_eq!(
        out.iter().map(|c| c.exists).collect::<Vec<_>>(),
        vec![true, false]
    );
    assert!(out[0].author_timestamp.is_some());
    assert_eq!(out[1].author_timestamp, None);
}

#[test]
fn a_commit_only_a_thread_names_joins_the_review_unpicked() {
    let t = make_repo();
    let graph = trunk_git::types::GraphResult {
        commits: vec![
            graph_commit(&t.d.to_string(), "D"),
            graph_commit(&t.c.to_string(), "C"),
        ],
        max_columns: 1,
    };

    let out = review_commits(
        &[t.c.to_string()],
        &[t.d.to_string(), t.c.to_string()],
        &[],
        &graph,
        &t.repo,
    );

    assert_eq!(
        out.iter()
            .map(|c| (c.summary.as_str(), c.picked))
            .collect::<Vec<_>>(),
        vec![("D", false), ("C", true)]
    );
}

#[test]
fn a_review_commit_trunk_minted_is_marked_a_snapshot() {
    let t = make_repo();
    let graph = trunk_git::types::GraphResult {
        commits: vec![
            graph_commit(&t.d.to_string(), "D"),
            graph_commit(&t.c.to_string(), "C"),
        ],
        max_columns: 1,
    };

    let out = review_commits(
        &[],
        &[t.d.to_string(), t.c.to_string()],
        &[t.c.to_string()],
        &graph,
        &t.repo,
    );

    assert_eq!(
        out.iter()
            .map(|c| (c.summary.as_str(), c.is_snapshot))
            .collect::<Vec<_>>(),
        vec![("D", false), ("C", true)]
    );
}

#[test]
fn list_session_commits_orphan_fallback() {
    let t = make_repo();
    // Graph contains only D; the session also selects A (absent from graph but
    // resolvable via find_commit) and a bogus OID (truly unresolvable).
    let graph = trunk_git::types::GraphResult {
        commits: vec![graph_commit(&t.d.to_string(), "D")],
        max_columns: 1,
    };
    let bogus = "0".repeat(40);
    let session = vec![t.d.to_string(), t.a.to_string(), bogus.clone()];
    let out = intersect_graph_order(&session, &graph, &t.repo);
    let oids: Vec<String> = out.iter().map(|c| c.oid.clone()).collect();
    // D from the graph, then the appended fallbacks — none silently dropped.
    assert!(oids.contains(&t.d.to_string()), "in-graph commit present");
    assert!(
        oids.contains(&t.a.to_string()),
        "orphan resolvable via find_commit must be appended"
    );
    assert!(
        oids.contains(&bogus),
        "unresolvable orphan must still appear (never dropped)"
    );
    let unresolved = out.iter().find(|c| c.oid == bogus).unwrap();
    assert_eq!(unresolved.summary, "(unavailable)");
}
