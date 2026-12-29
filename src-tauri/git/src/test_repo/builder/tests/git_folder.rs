use git2::Repository;
use tempfile::TempDir;

pub(super) fn commit_times(directory: &TempDir) -> Vec<i64> {
    let repo = opened(directory);
    let mut walk = repo.revwalk().unwrap();
    walk.push_head().unwrap();
    let mut times: Vec<i64> = walk
        .map(|oid| repo.find_commit(oid.unwrap()).unwrap().time().seconds())
        .collect();
    times.reverse();

    times
}

pub(super) fn loose_object_dirs(directory: &TempDir) -> Vec<String> {
    std::fs::read_dir(directory.path().join(".git/objects"))
        .unwrap()
        .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
        .filter(|name| name.len() == 2 && name.chars().all(|c| c.is_ascii_hexdigit()))
        .collect()
}

pub(super) fn pack_files(directory: &TempDir) -> usize {
    std::fs::read_dir(directory.path().join(".git/objects/pack"))
        .unwrap()
        .filter(|entry| entry.as_ref().unwrap().path().extension() == Some("pack".as_ref()))
        .count()
}

pub(super) fn ref_targets(directory: &TempDir) -> Vec<(String, git2::Oid)> {
    let repo = opened(directory);
    let mut targets: Vec<(String, git2::Oid)> = repo
        .references()
        .unwrap()
        .map(|reference| {
            let reference = reference.unwrap();
            (
                reference.name().unwrap().to_string(),
                reference.target().unwrap(),
            )
        })
        .collect();
    targets.sort();

    targets
}

pub(super) fn opened(directory: &TempDir) -> Repository {
    Repository::open(directory.path()).unwrap()
}
