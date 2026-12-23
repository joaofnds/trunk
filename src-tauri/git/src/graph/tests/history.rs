//! Generated histories, each rebuilt from its seed.

use git2::{Commit, Oid, Repository, Signature, Time};
use tempfile::TempDir;

/// A seeded xorshift, so a failing history can be rebuilt from its seed.
struct Seeded(u64);

impl Seeded {
    fn below(&mut self, bound: u64) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0 % bound
    }

    fn index(&mut self, length: usize) -> usize {
        usize::try_from(self.below(length as u64)).unwrap()
    }
}

pub(super) fn signature(seconds: i64) -> Signature<'static> {
    Signature::new("Fixture", "fixture@example.invalid", &Time::new(seconds, 0)).unwrap()
}

pub(super) fn generated_history(seed: u64) -> (TempDir, Repository) {
    let (directory, repo) = crate::test_repo::fixture();
    populate_history(&repo, seed);

    (directory, repo)
}

pub(super) fn walk_history(seed: u64) -> (TempDir, Repository) {
    let (directory, repo) = crate::test_repo::fixture();
    let objects = git2::Odb::new().unwrap();
    objects.add_new_mempack_backend(1).unwrap();
    repo.set_odb(&objects).unwrap();

    populate_history(&repo, seed);

    (directory, repo)
}

/// A history of merges, forks and commits sharing a second or going back in time, with
/// branches, remote branches, lightweight and annotated tags on random commits.
fn populate_history(repo: &Repository, seed: u64) {
    let mut random = Seeded(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1);
    let history = Commits::generated(repo, &mut random);

    history.branch(repo, &mut random);
    history.tag(repo, &mut random);
}

struct Commits {
    oids: Vec<Oid>,
    last_second: i64,
}

impl Commits {
    fn generated(repo: &Repository, random: &mut Seeded) -> Self {
        let tree_oid = repo.treebuilder(None).unwrap().write().unwrap();
        let tree = repo.find_tree(tree_oid).unwrap();
        let mut oids: Vec<Oid> = Vec::new();
        let mut seconds = 1_000_000_i64;
        for index in 0..(20 + random.below(60)) {
            seconds += match random.below(10) {
                0..=3 => 0,
                4 => -30,
                _ => i64::try_from(random.below(500)).unwrap(),
            };
            let parents: Vec<Commit> = random_parents(&oids, random)
                .iter()
                .map(|&oid| repo.find_commit(oid).unwrap())
                .collect();
            let parents: Vec<&Commit> = parents.iter().collect();
            // The author's clock runs backwards, so only the committer's time orders the walk.
            let author = signature(2_000_000 - seconds);
            let committer = signature(seconds);
            let message = format!("commit {index}");
            oids.push(
                repo.commit(None, &author, &committer, &message, &tree, &parents)
                    .unwrap(),
            );
        }

        Self {
            oids,
            last_second: seconds,
        }
    }

    fn any(&self, random: &mut Seeded) -> Oid {
        self.oids[random.index(self.oids.len())]
    }

    fn branch(&self, repo: &Repository, random: &mut Seeded) {
        let point = |name: &str, oid| repo.reference(name, oid, true, "fixture").unwrap();

        point("refs/heads/main", *self.oids.last().unwrap());
        for branch in 0..random.below(6) {
            point(&format!("refs/heads/b{branch}"), self.any(random));
        }
        for remote in 0..random.below(3) {
            point(&format!("refs/remotes/origin/r{remote}"), self.any(random));
        }
    }

    fn tag(&self, repo: &Repository, random: &mut Seeded) {
        for tag in 0..random.below(4) {
            let name = format!("t{tag}");
            let target = repo.find_object(self.any(random), None).unwrap();
            if random.below(2) == 0 {
                let tagger = signature(self.last_second);
                repo.tag(&name, &target, &tagger, "annotated", true)
                    .unwrap();
            } else {
                repo.tag_lightweight(&name, &target, true).unwrap();
            }
        }
    }
}

/// One of the last four of `earlier` as the first parent, and now and then any other of them
/// as a second. A history's first commit has none.
fn random_parents(earlier: &[Oid], random: &mut Seeded) -> Vec<Oid> {
    if earlier.is_empty() {
        return Vec::new();
    }

    let back = random.index(earlier.len().min(4));
    let mut parents = vec![earlier[earlier.len() - 1 - back]];
    if random.below(5) == 0 {
        let other = earlier[random.index(earlier.len())];
        if !parents.contains(&other) {
            parents.push(other);
        }
    }

    parents
}

pub(super) fn main_tip(repo: &Repository) -> Oid {
    repo.refname_to_id("refs/heads/main").unwrap()
}
