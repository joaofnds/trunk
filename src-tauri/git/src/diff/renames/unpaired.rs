use std::collections::{HashMap, VecDeque};
use std::hash::Hash;

use git2::{Delta, Diff, DiffDelta, Oid};

/// A file one side of a diff holds and the other does not.
pub(super) struct File {
    pub(super) path: Vec<u8>,
    id: Oid,
    status: Delta,
}

impl File {
    fn name(&self) -> &[u8] {
        self.path
            .rsplit(|byte| *byte == b'/')
            .next()
            .unwrap_or_default()
    }
}

/// The files a diff deleted and added, which it has paired into no rename.
#[derive(Default)]
pub(super) struct Unpaired {
    pub(super) deleted: Vec<File>,
    pub(super) added: Vec<File>,
}

impl Unpaired {
    pub(super) fn of(diff: &Diff<'_>) -> Self {
        let mut unpaired = Self::default();
        for delta in diff.deltas() {
            match delta.status() {
                Delta::Deleted | Delta::Typechange => {
                    unpaired.deleted.extend(file(&delta, &delta.old_file()));
                }
                Delta::Added => unpaired.added.extend(file(&delta, &delta.new_file())),
                _ => {}
            }
        }
        unpaired
    }

    pub(super) const fn comparisons(&self) -> usize {
        self.deleted.len().saturating_mul(self.added.len())
    }

    pub(super) const fn is_empty(&self) -> bool {
        self.deleted.is_empty() && self.added.is_empty()
    }

    pub(super) fn paths(&self) -> Vec<&[u8]> {
        self.deleted
            .iter()
            .chain(&self.added)
            .map(|file| file.path.as_slice())
            .collect()
    }

    pub(super) fn extend(&mut self, other: Self) {
        self.deleted.extend(other.deleted);
        self.added.extend(other.added);
    }

    /// Takes out each deleted file with an added one that holds the same contents.
    pub(super) fn take_identical(&mut self) -> Vec<(File, File)> {
        self.take_matching(|file| Some(file.id))
    }

    /// Takes out each deleted file with the added one of its name, where neither side has
    /// another of that name.
    pub(super) fn take_same_named(&mut self) -> Vec<(File, File)> {
        let deleted = names(&self.deleted);
        let added = names(&self.added);
        self.take_matching(|file| {
            let name = file.name();
            (deleted.get(name) == Some(&1) && added.get(name) == Some(&1)).then(|| name.to_vec())
        })
    }

    fn take_matching<K: Eq + Hash>(
        &mut self,
        key: impl Fn(&File) -> Option<K>,
    ) -> Vec<(File, File)> {
        let mut sources: HashMap<K, VecDeque<File>> = HashMap::new();
        let mut deleted = Vec::new();
        for file in self.deleted.drain(..) {
            match key(&file) {
                Some(key) if file.status == Delta::Deleted => {
                    sources.entry(key).or_default().push_back(file);
                }
                _ => deleted.push(file),
            }
        }

        let mut moves = Vec::new();
        let mut added = Vec::new();
        for file in self.added.drain(..) {
            match key(&file).and_then(|key| sources.get_mut(&key)?.pop_front()) {
                Some(source) => moves.push((source, file)),
                None => added.push(file),
            }
        }

        deleted.extend(sources.into_values().flatten());
        self.deleted = deleted;
        self.added = added;
        moves
    }
}

/// The path of each delta no rename can come from or go to.
pub(super) fn other_paths<'d>(diff: &'d Diff<'_>) -> Vec<&'d [u8]> {
    diff.deltas()
        .filter(|delta| {
            !matches!(
                delta.status(),
                Delta::Deleted | Delta::Typechange | Delta::Added
            )
        })
        .filter_map(|delta| delta.new_file().path_bytes())
        .collect()
}

fn file(delta: &DiffDelta<'_>, side: &git2::DiffFile<'_>) -> Option<File> {
    Some(File {
        path: side.path_bytes()?.to_vec(),
        id: side.id(),
        status: delta.status(),
    })
}

fn names(files: &[File]) -> HashMap<Vec<u8>, usize> {
    let mut names = HashMap::new();
    for file in files {
        *names.entry(file.name().to_vec()).or_default() += 1;
    }
    names
}
