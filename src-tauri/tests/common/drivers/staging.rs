use crate::common::context::TestContext;
use trunk_git::diff::DiffRequestOptions;
use trunk_git::error::TrunkError;
use trunk_git::staging::{self, LineActionOutcome, LineSelection};
use trunk_lib::commands::staging::WorkingTreeStatus;
use trunk_lib::file_diff::FileDiff;
use trunk_lib::shown_hunk::ShownHunk;
use trunk_lib::user_git;

impl TestContext {
    pub(crate) fn get_status(&self) -> Result<WorkingTreeStatus, TrunkError> {
        WorkingTreeStatus::read(&self.repo())
    }

    pub(crate) fn stage_file(&self, file_path: &str) -> Result<(), TrunkError> {
        staging::stage_paths(&self.repo(), &[file_path], user_git::command)
    }

    pub(crate) fn unstage_file(&self, file_path: &str) -> Result<(), TrunkError> {
        staging::unstage_paths(&self.repo(), &[file_path])
    }

    pub(crate) fn discard_file(&self, file_path: &str) -> Result<(), TrunkError> {
        staging::discard_paths(&self.repo(), &[file_path])
    }

    pub(crate) fn discard_files(&self, file_paths: &[&str]) -> Result<(), TrunkError> {
        let paths: Vec<String> = file_paths
            .iter()
            .map(std::string::ToString::to_string)
            .collect();
        staging::discard_paths(&self.repo(), &paths)
    }

    /// Discard every unstaged change, as the panel does once the user confirms the list
    pub(crate) fn discard_all(&self) -> Result<(), TrunkError> {
        let shown = self.get_status()?.unstaged;
        let paths: Vec<&str> = shown.iter().map(|file| file.path.as_str()).collect();
        self.discard_all_of(&paths)
    }

    /// Discard the unstaged changes the user confirmed, whatever else changed since
    pub(crate) fn discard_all_of(&self, confirmed: &[&str]) -> Result<(), TrunkError> {
        let paths: Vec<String> = confirmed.iter().map(|path| (*path).to_owned()).collect();
        staging::discard_all(&self.repo(), &paths)
    }

    pub(crate) fn stage_all(&self) -> Result<(), TrunkError> {
        staging::stage_all(&self.repo(), user_git::command)
    }

    /// The hunk at `hunk_index` of the file's unstaged diff, as the view shows it now.
    pub(crate) fn shown_unstaged_hunk(&self, file_path: &str, hunk_index: u32) -> ShownHunk {
        self.shown_unstaged_hunk_with_options(file_path, hunk_index, &DiffRequestOptions::default())
    }

    pub(crate) fn shown_unstaged_hunk_with_options(
        &self,
        file_path: &str,
        hunk_index: u32,
        options: &DiffRequestOptions,
    ) -> ShownHunk {
        let diff = self
            .diff_unstaged_with_options(file_path, options)
            .expect("diff_unstaged failed");
        shown(&diff, hunk_index)
    }

    /// The hunk at `hunk_index` of the file's staged diff, as the view shows it now.
    pub(crate) fn shown_staged_hunk(&self, file_path: &str, hunk_index: u32) -> ShownHunk {
        self.shown_staged_hunk_with_options(file_path, hunk_index, &DiffRequestOptions::default())
    }

    pub(crate) fn shown_staged_hunk_with_options(
        &self,
        file_path: &str,
        hunk_index: u32,
        options: &DiffRequestOptions,
    ) -> ShownHunk {
        let diff = self
            .diff_staged_with_options(file_path, options)
            .expect("diff_staged failed");
        shown(&diff, hunk_index)
    }

    pub(crate) fn stage_hunk(
        &self,
        file_path: &str,
        hunk_index: u32,
    ) -> Result<LineActionOutcome, TrunkError> {
        self.stage_hunk_with_options(file_path, hunk_index, &DiffRequestOptions::default())
    }

    pub(crate) fn stage_hunk_with_options(
        &self,
        file_path: &str,
        hunk_index: u32,
        options: &DiffRequestOptions,
    ) -> Result<LineActionOutcome, TrunkError> {
        let shown = self.shown_unstaged_hunk_with_options(file_path, hunk_index, options);
        staging::stage_lines(
            &self.repo(),
            file_path.as_bytes(),
            |hunk| shown.matches(hunk),
            LineSelection::WholeHunk,
            options,
        )
    }

    pub(crate) fn stage_shown_hunk(
        &self,
        file_path: &str,
        shown: &ShownHunk,
    ) -> Result<LineActionOutcome, TrunkError> {
        staging::stage_lines(
            &self.repo(),
            file_path.as_bytes(),
            |hunk| shown.matches(hunk),
            LineSelection::WholeHunk,
            &DiffRequestOptions::default(),
        )
    }

    pub(crate) fn unstage_hunk(
        &self,
        file_path: &str,
        hunk_index: u32,
    ) -> Result<LineActionOutcome, TrunkError> {
        self.unstage_hunk_with_options(file_path, hunk_index, &DiffRequestOptions::default())
    }

    pub(crate) fn unstage_hunk_with_options(
        &self,
        file_path: &str,
        hunk_index: u32,
        options: &DiffRequestOptions,
    ) -> Result<LineActionOutcome, TrunkError> {
        let shown = self.shown_staged_hunk_with_options(file_path, hunk_index, options);
        staging::unstage_lines(
            &self.repo(),
            file_path.as_bytes(),
            |hunk| shown.matches(hunk),
            LineSelection::WholeHunk,
            options,
        )
    }

    pub(crate) fn unstage_shown_hunk(
        &self,
        file_path: &str,
        shown: &ShownHunk,
    ) -> Result<LineActionOutcome, TrunkError> {
        staging::unstage_lines(
            &self.repo(),
            file_path.as_bytes(),
            |hunk| shown.matches(hunk),
            LineSelection::WholeHunk,
            &DiffRequestOptions::default(),
        )
    }

    pub(crate) fn discard_hunk(
        &self,
        file_path: &str,
        hunk_index: u32,
    ) -> Result<LineActionOutcome, TrunkError> {
        self.discard_hunk_with_options(file_path, hunk_index, &DiffRequestOptions::default())
    }

    pub(crate) fn discard_hunk_with_options(
        &self,
        file_path: &str,
        hunk_index: u32,
        options: &DiffRequestOptions,
    ) -> Result<LineActionOutcome, TrunkError> {
        let shown = self.shown_unstaged_hunk_with_options(file_path, hunk_index, options);
        staging::discard_lines(
            &self.repo(),
            file_path.as_bytes(),
            |hunk| shown.matches(hunk),
            LineSelection::WholeHunk,
            options,
        )
    }

    pub(crate) fn discard_shown_hunk(
        &self,
        file_path: &str,
        shown: &ShownHunk,
    ) -> Result<LineActionOutcome, TrunkError> {
        staging::discard_lines(
            &self.repo(),
            file_path.as_bytes(),
            |hunk| shown.matches(hunk),
            LineSelection::WholeHunk,
            &DiffRequestOptions::default(),
        )
    }

    /// Stages `content` under `name` without writing the file. The index accepts every
    /// name git does, and a filesystem can refuse one, as APFS refuses bytes that are not
    /// UTF-8.
    pub(crate) fn stage_only_in_the_index(&self, name: &[u8], content: &[u8]) {
        let repo = self.repo();
        let mut index = repo.index().unwrap();
        let id = repo.blob(content).unwrap();

        index
            .add(&trunk_git::index_entry::index_entry(name, id, 0o100_644))
            .unwrap();
        index.write().unwrap();
    }

    pub(crate) fn unstage_all(&self) -> Result<(), TrunkError> {
        staging::unstage_all(&self.repo())
    }

    pub(crate) fn stage_lines(
        &self,
        file_path: &str,
        hunk_index: u32,
        line_indices: &[u32],
    ) -> Result<LineActionOutcome, TrunkError> {
        self.stage_lines_with_options(
            file_path,
            hunk_index,
            line_indices,
            &DiffRequestOptions::default(),
        )
    }

    pub(crate) fn stage_lines_with_options(
        &self,
        file_path: &str,
        hunk_index: u32,
        line_indices: &[u32],
        options: &DiffRequestOptions,
    ) -> Result<LineActionOutcome, TrunkError> {
        let shown = self.shown_unstaged_hunk_with_options(file_path, hunk_index, options);
        staging::stage_lines(
            &self.repo(),
            file_path.as_bytes(),
            |hunk| shown.matches(hunk),
            LineSelection::Lines(line_indices),
            options,
        )
    }

    pub(crate) fn stage_shown_lines(
        &self,
        file_path: &str,
        shown: &ShownHunk,
        line_indices: &[u32],
    ) -> Result<LineActionOutcome, TrunkError> {
        staging::stage_lines(
            &self.repo(),
            file_path.as_bytes(),
            |hunk| shown.matches(hunk),
            LineSelection::Lines(line_indices),
            &DiffRequestOptions::default(),
        )
    }

    pub(crate) fn unstage_lines(
        &self,
        file_path: &str,
        hunk_index: u32,
        line_indices: &[u32],
    ) -> Result<LineActionOutcome, TrunkError> {
        self.unstage_lines_with_options(
            file_path,
            hunk_index,
            line_indices,
            &DiffRequestOptions::default(),
        )
    }

    pub(crate) fn unstage_lines_with_options(
        &self,
        file_path: &str,
        hunk_index: u32,
        line_indices: &[u32],
        options: &DiffRequestOptions,
    ) -> Result<LineActionOutcome, TrunkError> {
        let shown = self.shown_staged_hunk_with_options(file_path, hunk_index, options);
        staging::unstage_lines(
            &self.repo(),
            file_path.as_bytes(),
            |hunk| shown.matches(hunk),
            LineSelection::Lines(line_indices),
            options,
        )
    }

    pub(crate) fn discard_lines(
        &self,
        file_path: &str,
        hunk_index: u32,
        line_indices: &[u32],
    ) -> Result<LineActionOutcome, TrunkError> {
        self.discard_lines_with_options(
            file_path,
            hunk_index,
            line_indices,
            &DiffRequestOptions::default(),
        )
    }

    pub(crate) fn discard_lines_with_options(
        &self,
        file_path: &str,
        hunk_index: u32,
        line_indices: &[u32],
        options: &DiffRequestOptions,
    ) -> Result<LineActionOutcome, TrunkError> {
        let shown = self.shown_unstaged_hunk_with_options(file_path, hunk_index, options);
        staging::discard_lines(
            &self.repo(),
            file_path.as_bytes(),
            |hunk| shown.matches(hunk),
            LineSelection::Lines(line_indices),
            options,
        )
    }

    pub(crate) fn stage_files(&self, file_paths: &[&str]) -> Result<(), TrunkError> {
        let paths: Vec<String> = file_paths
            .iter()
            .map(std::string::ToString::to_string)
            .collect();
        staging::stage_paths(&self.repo(), &paths, user_git::command)
    }

    pub(crate) fn unstage_files(&self, file_paths: &[&str]) -> Result<(), TrunkError> {
        let paths: Vec<String> = file_paths
            .iter()
            .map(std::string::ToString::to_string)
            .collect();
        staging::unstage_paths(&self.repo(), &paths)
    }

    /// The text a path holds in the index, as staging left it.
    pub(crate) fn staged_content(&self, file_path: &str) -> String {
        String::from_utf8_lossy(&self.staged_bytes(file_path)).into_owned()
    }

    /// The bytes a path holds in the index, as staging left them.
    pub(crate) fn staged_bytes(&self, file_path: &str) -> Vec<u8> {
        let repo = self.repo();
        let entry = self.staged_entry(file_path);
        let blob = repo.find_blob(entry.id).expect("failed to read blob");

        blob.content().to_vec()
    }

    /// The mode a path holds in the index, such as `0o100_755` for an executable.
    pub(crate) fn staged_mode(&self, file_path: &str) -> u32 {
        self.staged_entry(file_path).mode
    }

    fn staged_entry(&self, file_path: &str) -> git2::IndexEntry {
        let index = self.repo().index().expect("failed to read index");

        index
            .get_path(std::path::Path::new(file_path), 0)
            .unwrap_or_else(|| panic!("{file_path} is not in the index"))
    }

    /// The paths whose index entry differs from HEAD's tree, as the staged list shows
    /// them, in byte order whatever case folding the platform's diff sorts by.
    pub(crate) fn paths_staged_over_head(&self) -> Vec<String> {
        let repo = self.repo();
        let head = repo.head().unwrap().peel_to_tree().unwrap();
        let diff = repo.diff_tree_to_index(Some(&head), None, None).unwrap();
        let mut paths: Vec<String> = diff
            .deltas()
            .filter_map(|delta| delta.new_file().path().map(|p| p.display().to_string()))
            .collect();
        paths.sort();

        paths
    }

    /// Runs `act` while another writer creates `file_path` and stages it. See
    /// `act_while_another_writer`.
    pub(crate) fn act_while_another_writer_stages<T: Send>(
        &mut self,
        file_path: &str,
        act: impl FnOnce(&mut Self) -> Result<T, TrunkError> + Send,
    ) -> Result<T, TrunkError> {
        std::fs::write(self.repo_path().join(file_path), file_path).unwrap();

        self.act_while_another_writer(
            |repo| {
                let mut index = repo.index().unwrap();
                index.add_path(std::path::Path::new(file_path)).unwrap();
                index
            },
            |_, mut index| index.write().unwrap(),
            act,
        )
    }

    /// Runs `act` while another writer holds the repository, interleaved as two
    /// overlapping commands are: that writer runs `read` before `act` starts, and runs
    /// `write` with what it read once `act` has finished or is waiting for the gate.
    pub(crate) fn act_while_another_writer<R, T: Send>(
        &mut self,
        read: impl FnOnce(&mut git2::Repository) -> R,
        write: impl FnOnce(&mut git2::Repository, R),
        act: impl FnOnce(&mut Self) -> Result<T, TrunkError> + Send,
    ) -> Result<T, TrunkError> {
        let mut repo = self.repo();
        let (queued, act_waits_or_ends) = std::sync::mpsc::channel();
        let ended = queued.clone();
        trunk_git::write_gate::on_next_wait(&repo, move || queued.send(()).unwrap());

        std::thread::scope(|scope| {
            let other = trunk_git::write_gate::hold(&mut repo, |repo| {
                let read = read(repo);
                let other = scope.spawn(|| {
                    let acted = act(self);
                    let _ = ended.send(());
                    acted
                });
                act_waits_or_ends.recv().unwrap();
                write(repo, read);
                Ok(other)
            })
            .expect("the other writer failed");

            other.join().expect("act panicked")
        })
    }

    /// Runs `act`, and `write` as another writer the moment `act`'s first hold of the
    /// repository releases it, before `act` goes on, so whatever `act` does after its
    /// gated body meets that writer's change.
    pub(crate) fn act_then_another_writer_at_release(
        &mut self,
        write: impl FnOnce(&mut git2::Repository) + Send + 'static,
        act: impl FnOnce(&mut Self) -> Result<(), TrunkError>,
    ) -> Result<(), TrunkError> {
        let path = self.repo_path().to_path_buf();
        trunk_git::write_gate::on_next_release(&self.repo(), move || {
            let mut repo = git2::Repository::open(path).unwrap();
            trunk_git::write_gate::hold(&mut repo, |repo| {
                write(repo);
                Ok(())
            })
            .unwrap();
        });

        act(self)
    }
}

/// What a second writer's Stage leaves: `file_path` staged as it reads on disk.
pub(crate) fn stage_path(repo: &git2::Repository, file_path: &str) {
    let mut index = repo.index().unwrap();
    index.add_path(std::path::Path::new(file_path)).unwrap();
    index.write().unwrap();
}

/// What a second writer's Unstage All leaves: the index set back to HEAD's tree.
pub(crate) fn unstage_everything(repo: &git2::Repository) {
    let head = repo.head().unwrap().peel_to_tree().unwrap();
    let mut index = repo.index().unwrap();
    index.read_tree(&head).unwrap();
    index.write().unwrap();
}

/// What the view sends for the hunk at `hunk_index` of a one-file diff.
fn shown(diff: &[FileDiff], hunk_index: u32) -> ShownHunk {
    let hunk = &diff[0].hunks[hunk_index as usize];

    ShownHunk {
        old_start: hunk.old_start,
        fingerprint: hunk.fingerprint.clone().expect("actionable hunk"),
    }
}
