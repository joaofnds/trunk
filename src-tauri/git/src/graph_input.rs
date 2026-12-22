//! The commit facts lane assignment does not read, and the hydration that turns a layout
//! back into `GraphResult`.
//!
//! `GraphSource` is everything `graph::snapshot` learns from a repository. Production builds it
//! with `graph::capture`; the golden suite parses it from a committed file. Both reach the
//! same `layout`, so a golden stays evidence about production for that half of the pipeline.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::sync::{Arc, OnceLock};
use ts_rs::TS;

use git2::Oid;
use serde::{Deserialize, Serialize};

use crate::placement::{self, PlacementInput};
use crate::types::{GraphCommit, GraphResult, RefLabel, RefType};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CommitFacts {
    pub summary: String,
    pub body: Option<String>,
    pub author_name: String,
    pub author_email: String,
    pub author_timestamp: i64,
}

/// Everything one walk reads from a repository.
///
/// `commits` is keyed over the walk members; `refs` is filtered to them, since only a
/// page member is ever hydrated. `stash_order` carries `stash_foreach`'s order, which
/// the algorithm does not need and the serialized form does — a `HashSet`'s iteration
/// order would differ between processes.
#[derive(Debug, Clone, Default)]
pub struct GraphSource {
    pub placement: PlacementInput,
    pub commits: HashMap<Oid, Arc<CommitFacts>>,
    pub refs: HashMap<Oid, Vec<RefLabel>>,
    pub stash_order: Vec<Oid>,
}

/// One fixture's committed input: the capture, plus the `wipCount` the app would pass
/// alongside the layout.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FixtureInput {
    #[serde(rename = "wipCount")]
    pub wip_count: usize,
    pub capture: CapturedGraph,
}

/// The committed form of a `GraphSource`.
///
/// Every map is a `BTreeMap` and `stashes` is the `stash_foreach` order rather than the
/// algorithm's set, so two captures of one repository produce the same bytes. This
/// shape never appears on a production path — routing the app through it would cost an
/// OID round-trip per commit on every graph refresh.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CapturedGraph {
    pub oids: Vec<String>,
    pub parents: BTreeMap<String, Vec<String>>,
    pub stashes: Vec<String>,
    pub head_tip: Option<String>,
    pub tracked_upstream: Option<String>,
    pub worktree_dirty: bool,
    pub commits: BTreeMap<String, CommitFacts>,
    pub refs: BTreeMap<String, Vec<RefLabel>>,
}

/// `Oid::from_str` accepts 1 to 40 hex characters and zero-pads the rest, so a truncated
/// OID would parse cleanly into a different commit. The length check is what stops that.
fn parse_oid(hex: &str) -> Oid {
    assert_eq!(hex.len(), 40, "graph_input: malformed oid {hex}");

    Oid::from_str(hex).unwrap_or_else(|_| panic!("graph_input: malformed oid {hex}"))
}

fn hex(oid: &Oid) -> String {
    oid.to_string()
}

impl CapturedGraph {
    pub fn from_source(source: &GraphSource) -> Self {
        let placement = &source.placement;

        Self {
            oids: placement.oids.iter().map(hex).collect(),
            parents: placement
                .parents
                .iter()
                .map(|(oid, ps)| (hex(oid), ps.iter().map(hex).collect()))
                .collect(),
            stashes: source.stash_order.iter().map(hex).collect(),
            head_tip: placement.head_tip.as_ref().map(hex),
            tracked_upstream: placement.tracked_upstream.as_ref().map(hex),
            worktree_dirty: placement.worktree_dirty,
            commits: source
                .commits
                .iter()
                .map(|(oid, facts)| (hex(oid), CommitFacts::clone(facts)))
                .collect(),
            refs: source
                .refs
                .iter()
                .map(|(oid, labels)| (hex(oid), labels.clone()))
                .collect(),
        }
    }

    pub fn to_source(&self) -> GraphSource {
        let stash_order: Vec<Oid> = self.stashes.iter().map(|s| parse_oid(s)).collect();

        GraphSource {
            placement: PlacementInput {
                oids: self.oids.iter().map(|s| parse_oid(s)).collect(),
                parents: self
                    .parents
                    .iter()
                    .map(|(oid, ps)| (parse_oid(oid), ps.iter().map(|p| parse_oid(p)).collect()))
                    .collect(),
                stashes: stash_order.iter().copied().collect::<HashSet<Oid>>(),
                head_tip: self.head_tip.as_deref().map(parse_oid),
                tracked_upstream: self.tracked_upstream.as_deref().map(parse_oid),
                worktree_dirty: self.worktree_dirty,
            },
            commits: self
                .commits
                .iter()
                .map(|(oid, facts)| (parse_oid(oid), Arc::new(facts.clone())))
                .collect(),
            refs: self
                .refs
                .iter()
                .map(|(oid, labels)| (parse_oid(oid), labels.clone()))
                .collect(),
            stash_order,
        }
    }
}

/// Which refs the user has hidden from the graph, as the frontend states it. Empty means
/// everything is visible, which is what a repository with no stored preference gets.
///
/// Every hidden thing is named here individually. The sidebar's section and remote toggles
/// are bulk actions over the rows they cover, not rules of their own, so a ref is hidden if
/// and only if it appears in one of these sets. Holding the group state separately let a row
/// be hidden by a rule its own eye did not show, which is the defect this shape removes
/// (João, 2026-09-02).
///
/// HEAD's own branch is never hidden: column 0, the WIP row and the head-lane extension all
/// assume `head_tip` is in the walk.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(default, rename_all = "camelCase")]
pub struct RefVisibility {
    /// Full ref names, as `RefLabel::name` carries them.
    pub hidden_refs: HashSet<String>,
    /// Stash commit OIDs in hex. A stash has no stable name, so it is keyed by its commit.
    pub hidden_stashes: HashSet<String>,
}

impl RefVisibility {
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.hidden_refs.is_empty() && self.hidden_stashes.is_empty()
    }

    fn hides(&self, label: &RefLabel) -> bool {
        !label.is_head && self.hidden_refs.contains(&label.name)
    }

    fn hides_stash(&self, oid: Oid) -> bool {
        self.hidden_stashes.contains(&oid.to_string())
    }
}

/// The pure stage between capture and placement: drop the hidden labels, then drop every
/// commit only they reached.
///
/// The roots are the commits the surviving labels point at, plus the visible stashes and
/// `head_tip`, which is in the walk whatever the refs say — hiding HEAD's branch is refused
/// at the label, and column 0, the WIP row and the head-lane extension all assume its tip.
///
/// `tracked_upstream` is deliberately **not** a root. It is usually named by a remote ref,
/// and hiding that ref has to drop the commits only it reached, which is the whole feature.
/// The upstream chain stays in `parents` regardless, so `head_lane_extension` can still walk
/// it: a parent list is a lookup, not a row.
///
/// Reachability is a pass over `PlacementInput::parents`, which carries a full parent list
/// for every walk member, so no repository is read here.
///
/// The surviving OIDs keep the capture's order. A subsequence of a topological order is
/// still topological over an ancestor-closed subset, so placement sees the walk it expects.
#[must_use]
#[expect(clippy::too_many_lines, reason = "predates the limit; split on edit")]
pub fn apply_visibility(source: &GraphSource, visibility: &RefVisibility) -> GraphSource {
    if visibility.is_empty() {
        return source.clone();
    }

    let mut refs: HashMap<Oid, Vec<RefLabel>> = HashMap::new();
    for (&oid, labels) in &source.refs {
        let kept: Vec<RefLabel> = labels
            .iter()
            .filter(|label| !visibility.hides(label))
            .cloned()
            .collect();
        if !kept.is_empty() {
            refs.insert(oid, kept);
        }
    }

    let stash_order: Vec<Oid> = source
        .stash_order
        .iter()
        .copied()
        .filter(|&oid| !visibility.hides_stash(oid))
        .collect();

    let mut roots: Vec<Oid> = refs.keys().copied().collect();
    roots.extend(stash_order.iter().copied());
    roots.extend(source.placement.head_tip);

    let reachable = reachable_from(&source.placement, &roots);

    let oids: Vec<Oid> = source
        .placement
        .oids
        .iter()
        .copied()
        .filter(|oid| reachable.contains(oid))
        .collect();

    GraphSource {
        placement: PlacementInput {
            // Every parent list the capture carried, including the chains above `head_tip`
            // and `tracked_upstream` that `parent_map` closed past the walk's own edge.
            // Narrowing this to the surviving rows would break `head_lane_extension`, which
            // follows the upstream chain beyond them.
            parents: source.placement.parents.clone(),
            stashes: source
                .placement
                .stashes
                .iter()
                .copied()
                .filter(|oid| reachable.contains(oid))
                .collect(),
            oids,
            head_tip: source.placement.head_tip,
            tracked_upstream: source.placement.tracked_upstream,
            worktree_dirty: source.placement.worktree_dirty,
        },
        commits: source
            .commits
            .iter()
            .filter(|(oid, _)| reachable.contains(oid))
            .map(|(&oid, facts)| (oid, Arc::clone(facts)))
            .collect(),
        refs: refs
            .into_iter()
            .filter(|(oid, _)| reachable.contains(oid))
            .collect(),
        stash_order: stash_order
            .into_iter()
            .filter(|oid| reachable.contains(oid))
            .collect(),
    }
}

/// Every OID reachable from `roots` through `parents`, roots included.
///
/// A parent absent from the map is a walk edge, not a defect: `parent_map` closes the
/// first-parent chains above `head_tip` and `tracked_upstream` past the walk, and every
/// other list stops at whatever the walk reached. Descending into one and keeping it is what
/// preserves those chains for the head lane's extension.
fn reachable_from(placement: &PlacementInput, roots: &[Oid]) -> HashSet<Oid> {
    let mut seen: HashSet<Oid> = HashSet::new();
    let mut stack: Vec<Oid> = Vec::new();

    for &root in roots {
        if placement.parents.contains_key(&root) && seen.insert(root) {
            stack.push(root);
        }
    }

    while let Some(oid) = stack.pop() {
        let Some(parents) = placement.parents.get(&oid) else {
            continue;
        };
        for &parent in parents {
            if placement.parents.contains_key(&parent) && seen.insert(parent) {
                stack.push(parent);
            }
        }
    }

    seen
}

/// Ref precedence when one commit carries several, matching the frontend's `sortRefs` so a
/// lane's name and the pill on its tip are always the same ref: HEAD first, then local
/// branch, tag, stash, remote branch.
fn ref_rank(label: &RefLabel) -> (u8, u8) {
    let by_type = match label.ref_type {
        RefType::LocalBranch => 0,
        RefType::Tag => 1,
        RefType::Stash => 2,
        RefType::RemoteBranch => 3,
    };

    (u8::from(!label.is_head), by_type)
}

/// The ref naming the lane `claim` opened, or `None` when nothing points at that commit.
///
/// Resolved against the whole walk rather than the page, which is what lets a row name a
/// lane whose tip has not been paged in yet.
fn lane_ref(source: &GraphSource, claim: Option<Oid>) -> Option<RefLabel> {
    source
        .refs
        .get(&claim?)?
        .iter()
        .min_by_key(|label| ref_rank(label))
        .cloned()
}

fn commit_facts(source: &GraphSource, oid: Oid) -> &CommitFacts {
    source
        .commits
        .get(&oid)
        .unwrap_or_else(|| panic!("graph_input: no commit facts for {oid}"))
}

fn parent_list(source: &GraphSource, oid: Oid) -> &[Oid] {
    source
        .placement
        .parents
        .get(&oid)
        .unwrap_or_else(|| panic!("graph_input: no parent list for {oid}"))
}

#[must_use]
pub fn layout(source: &GraphSource, offset: usize, limit: usize) -> GraphResult {
    let assigned = placement::assign_lanes(&source.placement);
    hydrate(source, &assigned, page_oids(source, offset, limit))
}

fn page_oids(source: &GraphSource, offset: usize, limit: usize) -> &[Oid] {
    let oids = &source.placement.oids;
    &oids[offset.min(oids.len())..offset.saturating_add(limit).min(oids.len())]
}

#[expect(clippy::too_many_lines, reason = "predates the limit; split on edit")]
fn hydrate(source: &GraphSource, assigned: &placement::Layout, page_oids: &[Oid]) -> GraphResult {
    let mut commits = Vec::with_capacity(page_oids.len());
    for &oid in page_oids {
        let facts = commit_facts(source, oid);
        let (column, edges, color_index, is_branch_tip, is_stash, claim) = assigned
            .placements
            .get(&oid)
            .map_or((0, vec![], 0, false, false, None), |p| {
                (
                    p.column,
                    p.edges.clone(),
                    p.color_index,
                    p.is_branch_tip,
                    p.is_stash,
                    p.lane_claim,
                )
            });
        let mut refs = source.refs.get(&oid).cloned().unwrap_or_default();
        for r in &mut refs {
            r.color_index = color_index;
        }
        let is_head = refs.iter().any(|r| r.is_head);

        let parents = parent_list(source, oid);
        let is_merge = !is_stash && parents.len() >= 2;
        // For stash commits, only expose the first parent (base commit)
        let parent_oids: Vec<String> = if is_stash {
            parents
                .first()
                .map(std::string::ToString::to_string)
                .into_iter()
                .collect()
        } else {
            parents
                .iter()
                .map(std::string::ToString::to_string)
                .collect()
        };
        let short_oid = &oid.to_string()[..7];

        commits.push(GraphCommit {
            oid: oid.to_string(),
            short_oid: short_oid.to_owned(),
            summary: facts.summary.clone(),
            body: facts.body.clone(),
            author_name: facts.author_name.clone(),
            author_email: facts.author_email.clone(),
            author_timestamp: facts.author_timestamp,
            parent_oids,
            column,
            color_index,
            edges,
            refs,
            is_head,
            is_merge,
            is_branch_tip,
            is_stash,
            in_head_chain: assigned.head_chain.contains(&oid),
            // Recoloured to this row's lane like the row's own refs above: the name is drawn
            // on the line it names, so it has to be that line's colour rather than whichever
            // one the ref carried when it was captured.
            lane_ref: lane_ref(source, claim).map(|mut label| {
                label.color_index = color_index;
                label
            }),
        });
    }

    GraphResult {
        commits,
        max_columns: assigned.max_columns,
    }
}

/// A captured history and its clean and dirty lane placements, each laid out the first
/// time an observation of that worktree state asks for it.
///
/// Row facts are hydrated only when a caller requests them; worktree changes select a plan
/// without walking or cloning the history again, and lay it out only once per history.
#[derive(Debug, Clone)]
pub struct GraphSnapshot {
    capture: Arc<GraphSource>,
    visible: Arc<GraphSource>,
    layouts: Arc<[OnceLock<placement::Layout>; 2]>,
    positions: Arc<HashMap<Oid, usize>>,
    visibility: RefVisibility,
    worktree_dirty: bool,
}

/// Explicit full-graph serialization, used by graph capture and fixture tools.
impl Serialize for GraphSnapshot {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        self.layout().serialize(serializer)
    }
}

impl GraphSnapshot {
    #[must_use]
    pub fn new(capture: GraphSource, visibility: RefVisibility) -> Self {
        let worktree_dirty = capture.placement.worktree_dirty;
        Self::prepare(Arc::new(capture), visibility, worktree_dirty)
    }

    /// The same history under another visibility, preserving its latest worktree state.
    #[must_use]
    pub fn with_visibility(&self, visibility: RefVisibility) -> Self {
        Self::prepare(Arc::clone(&self.capture), visibility, self.worktree_dirty)
    }

    /// The same history under another worktree observation, its layout laid out now if no
    /// earlier observation of that state did; the immutable history remains shared.
    #[must_use]
    pub fn with_worktree_dirty(&self, worktree_dirty: bool) -> Self {
        Self {
            worktree_dirty,
            ..self.clone()
        }
        .laid_out()
    }

    #[must_use]
    pub const fn worktree_dirty(&self) -> bool {
        self.worktree_dirty
    }

    #[must_use]
    pub const fn visibility(&self) -> &RefVisibility {
        &self.visibility
    }

    /// History identity and the worktree observation, used by publication fences.
    #[must_use]
    pub fn same_capture_as(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.capture, &other.capture) && self.worktree_dirty == other.worktree_dirty
    }

    /// Whether both hold the same captured history, whatever their visibility or
    /// worktree observation.
    #[must_use]
    pub fn same_history_as(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.capture, &other.capture)
    }

    /// Every captured commit's facts, hidden refs' commits included, for a reader
    /// that must tell a rewritten commit from a hidden one.
    #[must_use]
    pub fn captured_commits(&self) -> &HashMap<Oid, Arc<CommitFacts>> {
        &self.capture.commits
    }

    /// Visible history order, without hydrating rows or cloning commit text.
    #[must_use]
    pub fn oids(&self) -> &[Oid] {
        &self.visible.placement.oids
    }

    /// Facts for history search; querying does not materialize graph rows.
    pub fn commits(&self) -> impl Iterator<Item = (Oid, &CommitFacts, &[RefLabel])> {
        self.oids().iter().map(|&oid| {
            (
                oid,
                commit_facts(&self.visible, oid),
                self.visible.refs.get(&oid).map_or(&[][..], Vec::as_slice),
            )
        })
    }

    #[must_use]
    pub fn page(&self, offset: usize, limit: usize) -> GraphResult {
        hydrate(
            &self.visible,
            self.plan(),
            page_oids(&self.visible, offset, limit),
        )
    }

    /// The row a commit sits in, when the graph shows it.
    #[must_use]
    pub fn row_of(&self, oid: Oid) -> Option<usize> {
        self.positions.get(&oid).copied()
    }

    /// Requested review members in graph order, without hydrating unrelated history.
    #[must_use]
    pub fn select(&self, oids: impl Iterator<Item = Oid>) -> GraphResult {
        let mut positions: Vec<_> = oids
            .filter_map(|oid| self.positions.get(&oid).copied())
            .collect();

        positions.sort_unstable();
        positions.dedup();

        let oids: Vec<_> = positions
            .into_iter()
            .map(|position| self.oids()[position])
            .collect();

        hydrate(&self.visible, self.plan(), &oids)
    }

    /// Materialize the full graph only for callers explicitly asking for every row.
    #[must_use]
    pub fn layout(&self) -> GraphResult {
        self.page(0, usize::MAX)
    }

    fn prepare(capture: Arc<GraphSource>, visibility: RefVisibility, worktree_dirty: bool) -> Self {
        let visible = if visibility.is_empty() {
            Arc::clone(&capture)
        } else {
            Arc::new(apply_visibility(&capture, &visibility))
        };
        let positions = Arc::new(
            visible
                .placement
                .oids
                .iter()
                .enumerate()
                .map(|(index, &oid)| (oid, index))
                .collect(),
        );

        Self {
            capture,
            visible,
            layouts: Arc::new([OnceLock::new(), OnceLock::new()]),
            positions,
            visibility,
            worktree_dirty,
        }
        .laid_out()
    }

    /// This observation with its own plan laid out, so that reading its rows never lays out
    /// a history while a reader waits.
    fn laid_out(self) -> Self {
        self.plan();
        self
    }

    /// Lay out the worktree state this observation does not hold, so that a later
    /// observation of it only selects its plan. Meant to run off the path a user waits on.
    pub fn lay_out_unobserved_worktree_state(&self) {
        self.plan_for(!self.worktree_dirty);
    }

    fn plan(&self) -> &placement::Layout {
        self.plan_for(self.worktree_dirty)
    }

    /// The layout for `worktree_dirty`, laid out the first time it is asked for.
    fn plan_for(&self, worktree_dirty: bool) -> &placement::Layout {
        self.layouts[usize::from(worktree_dirty)].get_or_init(|| {
            let mut input = self.visible.placement.clone();
            input.worktree_dirty = worktree_dirty;
            placement::assign_lanes(&input)
        })
    }
}

#[cfg(test)]
mod snapshot_sharing_tests {
    use super::*;

    #[test]
    fn a_capture_lays_out_only_the_worktree_state_it_observed() {
        let clean = GraphSnapshot::new(GraphSource::default(), RefVisibility::default());

        assert!(clean.layouts[0].get().is_some());
        assert!(clean.layouts[1].get().is_none());
    }

    #[test]
    fn laying_out_ahead_lays_out_the_worktree_state_not_observed() {
        let clean = GraphSnapshot::new(GraphSource::default(), RefVisibility::default());

        clean.lay_out_unobserved_worktree_state();

        assert!(clean.layouts[1].get().is_some());
    }

    #[test]
    fn a_new_worktree_observation_lays_out_its_state_before_any_read() {
        let clean = GraphSnapshot::new(GraphSource::default(), RefVisibility::default());

        let dirty = clean.with_worktree_dirty(true);

        assert!(dirty.layouts[1].get().is_some());
    }

    #[test]
    fn worktree_observations_share_both_placement_plans() {
        let clean = GraphSnapshot::new(GraphSource::default(), RefVisibility::default());
        let dirty = clean.with_worktree_dirty(true);
        let restored = dirty.with_worktree_dirty(false);

        for observation in [&dirty, &restored] {
            assert!(Arc::ptr_eq(&clean.capture, &observation.capture));
            assert!(Arc::ptr_eq(&clean.visible, &observation.visible));
            assert!(Arc::ptr_eq(&clean.layouts, &observation.layouts));
            assert!(Arc::ptr_eq(&clean.positions, &observation.positions));
        }
    }
}
