use std::collections::HashMap;

use git2::Oid;

use crate::error::TrunkError;

/// The commits reachable from `tips`, children before parents and newer before older
/// among the rest, in exactly the order libgit2 1.9's `TOPOLOGICAL | TIME` revwalk gives.
/// `read` answers a commit's parents and committer time, so the order needs no repository
/// and a capture can answer from commits it has already read.
///
/// libgit2 orders the walk with a binary heap of the commits whose children have all gone
/// out, newest on top, and two commits of the same second come out in whatever order that
/// heap keeps. So this keeps the same heap, fed in the same order: the tips first, the last
/// pushed first, then each parent as its last child goes out. libgit2 also files every
/// commit into a list sorted by date first, which changes nothing here: only the tips' order
/// in that list reaches the heap, and the list never reorders them.
pub(super) fn walk_order(
    tips: &[Oid],
    read: impl FnMut(Oid) -> Result<(Vec<Oid>, i64), TrunkError>,
) -> Result<Vec<Oid>, TrunkError> {
    let mut history = History::default();
    let starts = history.start_from(tips);
    history.read_reachable(read)?;

    Ok(history.in_order(&starts))
}

/// The commits of one walk, each held by the place it was first met at.
#[derive(Default)]
struct History {
    nodes: Vec<WalkNode>,
    places: HashMap<Oid, usize>,
}

/// One commit as the walk sees it.
struct WalkNode {
    oid: Oid,
    parents: Vec<usize>,
    committer_time: i64,
    /// A commit is ready to go out once none of its children are left to.
    children_left: usize,
}

impl History {
    /// The places the walk starts from. A tip pushed twice starts it once, from where it was
    /// first pushed.
    fn start_from(&mut self, tips: &[Oid]) -> Vec<usize> {
        let mut starts = Vec::new();
        for &tip in tips.iter().rev() {
            let met = self.nodes.len();
            let place = self.place_of(tip);
            if self.nodes.len() > met {
                starts.push(place);
            }
        }

        starts
    }

    fn place_of(&mut self, oid: Oid) -> usize {
        *self.places.entry(oid).or_insert_with(|| {
            self.nodes.push(WalkNode {
                oid,
                parents: Vec::new(),
                committer_time: 0,
                children_left: 0,
            });
            self.nodes.len() - 1
        })
    }

    /// Read every commit the starts reach, once each. A commit that will not read fails the
    /// walk, as it fails libgit2's.
    fn read_reachable(
        &mut self,
        mut read: impl FnMut(Oid) -> Result<(Vec<Oid>, i64), TrunkError>,
    ) -> Result<(), TrunkError> {
        let mut place = 0;
        while place < self.nodes.len() {
            let (parents, committer_time) = read(self.nodes[place].oid)?;
            let parents: Vec<usize> = parents
                .into_iter()
                .map(|parent| self.place_of(parent))
                .collect();
            for &parent in &parents {
                self.nodes[parent].children_left += 1;
            }
            self.nodes[place].parents = parents;
            self.nodes[place].committer_time = committer_time;
            place += 1;
        }

        Ok(())
    }

    fn in_order(mut self, starts: &[usize]) -> Vec<Oid> {
        let mut ready = TimeHeap::default();
        for &start in starts {
            if self.nodes[start].children_left == 0 {
                ready.insert(&self.nodes, start);
            }
        }

        let mut order = Vec::with_capacity(self.nodes.len());
        while let Some(next) = ready.pop(&self.nodes) {
            for edge in 0..self.nodes[next].parents.len() {
                let parent = self.nodes[next].parents[edge];
                self.nodes[parent].children_left -= 1;
                if self.nodes[parent].children_left == 0 {
                    ready.insert(&self.nodes, parent);
                }
            }
            order.push(self.nodes[next].oid);
        }

        order
    }
}

/// libgit2's `git_pqueue` keyed on commit time, newest on top, with its exact sift rules,
/// since which of two commits of the same second comes out first is decided by them.
#[derive(Default)]
struct TimeHeap(Vec<usize>);

impl TimeHeap {
    /// Whether `a` belongs below `b`, which is when `git_commit_list_time_cmp` answers
    /// that `a` is the older.
    const fn below(nodes: &[WalkNode], a: usize, b: usize) -> bool {
        nodes[a].committer_time < nodes[b].committer_time
    }

    fn insert(&mut self, nodes: &[WalkNode], node: usize) {
        let heap = &mut self.0;
        heap.push(node);

        let mut slot = heap.len() - 1;
        while slot > 0 {
            let parent = (slot - 1) >> 1;
            if !Self::below(nodes, heap[parent], node) {
                break;
            }
            heap[slot] = heap[parent];
            slot = parent;
        }
        heap[slot] = node;
    }

    fn pop(&mut self, nodes: &[WalkNode]) -> Option<usize> {
        let heap = &mut self.0;
        let top = *heap.first()?;
        let last = heap.pop()?;
        if heap.is_empty() {
            return Some(top);
        }

        let mut slot = 0;
        loop {
            let mut kid = 2 * slot + 1;
            if kid >= heap.len() {
                break;
            }
            if kid + 1 < heap.len() && Self::below(nodes, heap[kid], heap[kid + 1]) {
                kid += 1;
            }
            if !Self::below(nodes, last, heap[kid]) {
                break;
            }
            heap[slot] = heap[kid];
            slot = kid;
        }
        heap[slot] = last;

        Some(top)
    }
}
