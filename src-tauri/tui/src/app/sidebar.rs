use std::collections::BTreeMap;

use trunk_git::commit_id::CommitId;
use trunk_git::refs::{LocalBranch, Refs, RemoteTrackingBranch, Tag};
use trunk_git::stash::Stash;

use super::Motion;
use super::motion::{Place, View};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Section {
    Local,
    Remote,
    Tags,
    Stashes,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Entry {
    Gap,
    Heading {
        section: Section,
        count: usize,
    },
    /// Nothing where the name of its branches holds no remote.
    Remote(Option<String>),
    Ref {
        section: Section,
        /// What names the ref across reloads, where its label does not: its full ref
        /// name, or a stash's commit, since every new stash shifts the others' places.
        id: String,
        label: String,
        is_head: bool,
        tip: Option<CommitId>,
        ahead: usize,
        behind: usize,
    },
}

impl Entry {
    fn id(&self) -> Option<&str> {
        match self {
            Self::Ref { id, .. } => Some(id),
            Self::Gap | Self::Heading { .. } | Self::Remote(_) => None,
        }
    }

    fn plain(section: Section, Named { id, label }: Named, tip: Option<CommitId>) -> Self {
        Self::Ref {
            section,
            id,
            label,
            is_head: false,
            tip,
            ahead: 0,
            behind: 0,
        }
    }
}

struct Named {
    id: String,
    label: String,
}

pub struct Sidebar {
    entries: Vec<Entry>,
    view: View,
}

impl Sidebar {
    pub(super) fn of(refs: &Refs) -> Self {
        let entries = entries(refs);
        let view = View::of(first_ref(&entries));

        Self { entries, view }
    }

    #[must_use]
    pub fn entries(&self) -> &[Entry] {
        &self.entries
    }

    #[must_use]
    pub const fn row(&self) -> usize {
        self.view.selected()
    }

    #[must_use]
    pub const fn offset(&self) -> usize {
        self.view.offset()
    }

    pub(crate) const fn show_selection(&mut self, height: usize) {
        self.view.show_selection(height);
    }

    pub(super) fn selected_tip(&self) -> Option<CommitId> {
        match self.entries.get(self.row())? {
            Entry::Ref { tip, .. } => *tip,
            Entry::Gap | Entry::Heading { .. } | Entry::Remote(_) => None,
        }
    }

    pub(super) fn reload(&mut self, refs: &Refs) {
        let selected = self
            .entries
            .get(self.row())
            .and_then(Entry::id)
            .map(str::to_owned);

        self.entries = entries(refs);
        let row = selected
            .and_then(|id| {
                self.entries
                    .iter()
                    .position(|entry| entry.id() == Some(id.as_str()))
            })
            .unwrap_or_else(|| first_ref(&self.entries));
        self.view.follow_selection_to(row);
    }

    pub(super) fn move_by(&mut self, motion: Motion, page: usize) {
        let refs: Vec<usize> = self
            .entries
            .iter()
            .enumerate()
            .filter(|(_, entry)| matches!(entry, Entry::Ref { .. }))
            .map(|(index, _)| index)
            .collect();
        let Some(current) = refs.iter().position(|&index| index == self.row()) else {
            return;
        };

        let place = Place {
            index: current,
            count: refs.len(),
        };
        let target = match motion {
            Motion::PageDown => {
                let line = self.row() + page;
                refs.iter()
                    .rposition(|&index| index <= line)
                    .filter(|&reached| reached > current)
                    .unwrap_or_else(|| place.moved(Motion::Down, page))
            }
            Motion::PageUp => {
                let line = self.row().saturating_sub(page);
                refs.iter()
                    .position(|&index| index >= line)
                    .filter(|&reached| reached < current)
                    .unwrap_or_else(|| place.moved(Motion::Up, page))
            }
            Motion::Up | Motion::Down | Motion::Top | Motion::Bottom => place.moved(motion, page),
        };
        self.view.select(refs[target]);
    }
}

fn entries(refs: &Refs) -> Vec<Entry> {
    let sections: [(Section, usize, Vec<Entry>); 4] = [
        (
            Section::Local,
            refs.local.len(),
            refs.local.iter().map(local_entry).collect(),
        ),
        (
            Section::Remote,
            refs.remote.len(),
            remote_entries(&refs.remote),
        ),
        (
            Section::Tags,
            refs.tags.len(),
            refs.tags.iter().map(tag_entry).collect(),
        ),
        (
            Section::Stashes,
            refs.stashes.len(),
            refs.stashes.iter().map(stash_entry).collect(),
        ),
    ];

    let mut entries = Vec::new();
    for (section, count, lines) in sections {
        if count == 0 {
            continue;
        }

        if !entries.is_empty() {
            entries.push(Entry::Gap);
        }
        entries.push(Entry::Heading { section, count });
        entries.extend(lines);
    }

    entries
}

fn local_entry(branch: &LocalBranch) -> Entry {
    Entry::Ref {
        section: Section::Local,
        id: format!("refs/heads/{}", branch.name),
        label: branch.name.to_string(),
        is_head: branch.is_head,
        tip: branch.tip,
        ahead: branch.ahead,
        behind: branch.behind,
    }
}

fn tag_entry(tag: &Tag) -> Entry {
    Entry::plain(
        Section::Tags,
        Named {
            id: tag.name.clone(),
            label: tag.short_name.clone(),
        },
        tag.tip,
    )
}

fn stash_entry(stash: &Stash) -> Entry {
    Entry::plain(
        Section::Stashes,
        Named {
            id: stash.oid.to_string(),
            label: format!("{} {}", stash.label(), stash.message),
        },
        Some(stash.oid),
    )
}

fn remote_entries(branches: &[RemoteTrackingBranch]) -> Vec<Entry> {
    let mut by_remote: BTreeMap<Option<&str>, Vec<(&str, &RemoteTrackingBranch)>> = BTreeMap::new();
    for branch in branches {
        let (remote, label) = branch.remote_and_name();
        by_remote.entry(remote).or_default().push((label, branch));
    }

    let mut lines = Vec::new();
    for (remote, branches) in by_remote {
        lines.push(Entry::Remote(remote.map(str::to_owned)));
        lines.extend(branches.into_iter().map(|(label, branch)| {
            Entry::plain(
                Section::Remote,
                Named {
                    id: format!("refs/remotes/{}", branch.name),
                    label: label.to_owned(),
                },
                branch.tip,
            )
        }));
    }

    lines
}

fn first_ref(entries: &[Entry]) -> usize {
    entries
        .iter()
        .position(|entry| matches!(entry, Entry::Ref { .. }))
        .unwrap_or(0)
}
