<script lang="ts">
import { onDestroy, tick, untrack } from "svelte";
import { ROW_HEIGHT } from "../lib/chrome-heights.js";
import {
	type CoalescedTask,
	createCoalescedTask,
} from "../lib/coalesced-task.js";
import { ColumnPans } from "../lib/column-pans.svelte.js";
import { authorShowsName } from "../lib/column-widths.js";
import { showCommitMenu, showStashMenu } from "../lib/commit-menu.js";
import type { SelectModifiers } from "../lib/compare-select.js";
import { errorMessage, reportErrorToast } from "../lib/error-report.js";
import type { FormRequest } from "../lib/form-request.js";
import { GraphColumns } from "../lib/graph-columns.svelte.js";
import { TABLE_INSET_X } from "../lib/graph-constants.js";
import { graphKeyTarget, isGraphKey } from "../lib/graph-keys.js";
import { centredRowTop, openingScrollTop } from "../lib/graph-scroll.js";
import { isTrunkError, safeInvoke } from "../lib/invoke.js";
import { focusInEditable, keyChord } from "../lib/keyboard.js";
import { failedForNoConnection } from "../lib/machine-connections.svelte.js";
import {
	checkOutRef,
	type GraphRef,
	type RefPointer,
	showRefMenu,
} from "../lib/ref-menu.js";
import type { RemoteState } from "../lib/remote-state.svelte.js";
import type { ReviewCommentsManager } from "../lib/review-comments.svelte.js";
import { getScheduler } from "../lib/scheduler.js";
import { createHorizontalScrollSync } from "../lib/scroll-sync.js";
import { measureTextWidth } from "../lib/text-measure.js";
import type {
	DiffStat,
	GraphCommit,
	GraphResponse,
	RebasePreviewTarget,
	ReviewTally,
	SearchResult,
	StashEntry,
	WipStats,
} from "../lib/types.js";
import Button from "../lib/ui/Button.svelte";
import { withWipRow } from "../lib/wip-row.js";
import CommitRow from "./CommitRow.svelte";
import GraphHeader from "./GraphHeader.svelte";
import GraphOverlay from "./GraphOverlay.svelte";
import GraphSkeleton from "./GraphSkeleton.svelte";
import InputDialog from "./InputDialog.svelte";
import SearchBar from "./SearchBar.svelte";
import VirtualList from "./VirtualList.svelte";

interface Props {
	/** The initial page has settled and its rows or error have rendered. */
	onready?: () => void;
	repoPath: string;
	/** The tab's remote operation, which a remote delete from a menu runs as. */
	remoteState: RemoteState;
	/** The checked-out branch, read from every ref, so it is known while HEAD's row
	 *  is not yet loaded. Undefined while HEAD is detached and until the refs load. */
	headBranch?: string;
	oncommitselect?: (oid: string, mods?: SelectModifiers) => void;
	oncomparecommits?: (baseOid: string, targetOid: string) => void;
	oncommitnavigate?: (oid: string) => void;
	/** Captures parent navigation, including a ref lookup whose OID is still unknown. */
	snapshotNavigationIntent?: () => () => boolean;
	// Reports the WIP-inclusive display list + pagination state whenever they
	// change, so the parent can compute commit nav (pager + child chips) itself
	// via computeCommitNav from the rows this graph last reported.
	oncommitschange?: (displayItems: GraphCommit[], hasMore: boolean) => void;
	wipCount?: number;
	wipMessage?: string;
	wipStats?: WipStats;
	onWipClick?: () => void;
	/** The WIP row's message labels the commit draft's Summary field: a click
	 *  on it asks for that field. */
	onFocusDraftSummary?: () => void;
	/** True while the commit draft's Summary field has the focus. */
	draftSummaryFocused?: boolean;
	refreshSignal?: number;
	/** Last notification captured successfully, retained by RepoView across pane changes. */
	consumedRefreshSignal?: number;
	onrefreshconsumed?: (generation: number) => void;
	wipRefreshSignal?: number;
	cachedGraphRevision?: number;
	refreshImmediately?: boolean;
	/** The commit whose details are shown. */
	selectedCommitOid?: string | null;
	/** The commit the user chose last, which is the one above unless its details
	 *  are still being read. Its row reads as selected, and the keys move from it. */
	navigationCommitOid?: string | null;
	/** OIDs of the active compare's picked rows, highlighted like the selection. */
	compareOids?: ReadonlySet<string>;
	onopenrebaseeditor?: (target: RebasePreviewTarget) => void;
	onopenmessageeditor?: (
		defaultValue: string,
		title: string,
	) => Promise<string | null>;
	/** Whether this graph owns the active tab's center pane. */
	tabActive: boolean;
	/** Filtered per-commit badge projection from RepoView. */
	commentCounts: Map<string, number>;
	commentTallies: Map<string, ReviewTally>;
	/** Shared comments store; supplies the commented oids and the active review. */
	reviewComments?: ReviewCommentsManager;
	/** Whether BranchSidebar's stored-visibility read for this repo has resolved
	 *  (and, if it hid anything, pushed to the backend). The first page load
	 *  waits on this so it never paints against the backend's unfiltered
	 *  default -- open_repo always builds its first graph with nothing hidden,
	 *  since the backend has nothing stored for a path it has not seen yet.
	 *  Defaults true: only RepoView has a BranchSidebar sibling to gate on. */
	visibilityResolved?: boolean;
	/** Whether the parent's `repo-changed` listener has finished registering.
	 *  The first page waits on it, so a change reported before that page's read
	 *  arrives as an unchecked page and one reported after it as an event, and
	 *  none falls between the two. Defaults true for the same reason. */
	repoListenerSettled?: boolean;
}

let {
	repoPath,
	remoteState,
	headBranch,
	onready,
	oncommitselect,
	oncomparecommits,
	oncommitnavigate,
	snapshotNavigationIntent,
	oncommitschange,
	wipCount = 0,
	wipMessage = "",
	wipStats,
	onWipClick,
	onFocusDraftSummary,
	draftSummaryFocused = false,
	refreshSignal,
	consumedRefreshSignal = 0,
	onrefreshconsumed,
	wipRefreshSignal,
	cachedGraphRevision,
	refreshImmediately = false,
	selectedCommitOid,
	navigationCommitOid = selectedCommitOid,
	compareOids = new Set<string>(),
	onopenrebaseeditor,
	onopenmessageeditor,
	tabActive,
	commentCounts,
	commentTallies,
	reviewComments,
	// Defaults true (load immediately) rather than false: RepoView is the one
	// caller that has a BranchSidebar sibling to gate on and opts in explicitly.
	// Every other caller -- tests included -- has nothing else resolving a
	// visibility set for this repo, so there is nothing to wait for.
	visibilityResolved: refVisibilityResolved = true,
	repoListenerSettled = true,
}: Props = $props();
const pagesReadable = $derived(refVisibilityResolved && repoListenerSettled);
const scheduler = getScheduler();
// The staging panel shows the uncommitted changes while no commit is selected
// and nothing is compared, and their row reads as selected then, until a commit
// is chosen.
const uncommittedChangesShown = $derived(
	!navigationCommitOid && compareOids.size === 0,
);

// Per-row comment badge count, from counts already built under the thread
// filter, so hidden threads count nothing. The WIP row's oid is the literal
// "__wip__" key the store folds snapshot counts into.
function commentCountFor(oid: string): number {
	return commentCounts.get(oid) ?? 0;
}

function commentTallyFor(oid: string): ReviewTally | null {
	return commentTallies.get(oid) ?? null;
}

const BATCH = 200;
/** Stand-ins for the rows of the first page, and under the loaded rows for the
 *  ones of the next. */
const SKELETON_COUNT = 10;
const PAGE_SKELETON_COUNT = 3;
/** How many times scrollToOid asks again for a page that did not land before it
 *  gives up. Above 1 so a page dropped by the stale-page guard is retried
 *  against the rebuilt graph, low enough that a persistent failure stops
 *  quickly. */
const PAGE_ATTEMPT_BUDGET = 3;

type PageResult = "appended" | "target_absent" | "failed" | "stale";

interface PageRequest {
	through: string | undefined;
	result: Promise<PageResult>;
}

/** Stands in for the session membership Set when no comments rune is supplied. */
const EMPTY_OIDS: ReadonlySet<string> = new Set();

// Measured row height from VirtualList. At non-100% browser zoom, sub-pixel
// snapping makes the actual rendered row height differ slightly from the CSS
// value (ROW_HEIGHT). Over thousands of rows, using the CSS constant for
// SVG coordinates causes progressive drift. svgRowHeight tracks the real
// measured height so the SVG overlay stays aligned with the DOM rows.
let svgRowHeight = $state(ROW_HEIGHT);

// Rows arrive laid out and are never edited in place, so each change replaces
// the list. Deep state would wrap every row in a proxy, and each append re-reads
// every loaded row through those proxies in the lane, path and pill passes.
let commits = $state.raw<GraphCommit[]>([]);
let maxColumns = $state(1);
let hasMore = $state(true);
let pendingPage = $state.raw<PageRequest>();
const loading = $derived(pendingPage !== undefined);
let error = $state<string | null>(null);
let offset = $state(0);
let scrollSequence = 0;
let listRef = $state<{
	scroll: (opts: {
		index: number;
		smoothScroll?: boolean;
		align?: "auto" | "top" | "bottom" | "nearest";
	}) => Promise<void>;
} | null>(null);
let scrolledToHead = false;
let containerRef = $state<HTMLDivElement | null>(null);
let header = $state<GraphHeader | null>(null);

/** The virtual list's scroller, or null while the list is not mounted. */
function listViewport(): HTMLElement | null {
	return (
		containerRef?.querySelector<HTMLElement>(".virtual-list-viewport") ?? null
	);
}

// The column header and the rows scroll sideways as one. The viewport belongs to
// the virtual list, so it is registered each time the list mounts.
const syncTableScroll = createHorizontalScrollSync();

$effect(() => {
	if (!listRef) return;

	const viewport = listViewport();
	if (!viewport) return;

	return syncTableScroll(viewport).destroy;
});

// Diff column: per-oid stats for loaded history commits + the WIP row's stat.
// Reassigned (never mutated) so the deeply-reactive Map drives re-render. All
// fetches are gated on columns.visible.diff so a hidden column does zero work.
let commitStats = $state<Map<string, DiffStat>>(new Map());
let wipDiffStat = $state<DiffStat | undefined>(undefined);
// Gate: columnVisibility starts at the optimistic default (diff: true) and is
// overwritten asynchronously from the persisted store. Until that resolves we
// don't know the real visibility, so no stat fetch fires — otherwise a user who
// persisted diff:false pays a full page + WIP diff computation on every load for
// a column they turned off.
let statsWereActive = false;
let renderedStart = $state(0);
let renderedEnd = $state(0);
let attemptedStats = new Set<string>();
let graphActive = true;

// Whole-graph generation. showGraph can replace the page independently while a
// refresh is active, so an older response must not overwrite that replacement.
let refreshSeq = 0;
let graphRevision = $state(0);
let graphReady = $state(false);
let depthRecovery:
	| { revision: number; sequence: number; result: Promise<void> }
	| undefined;

/** Marks a graph as shown. The view's first graph can predate a change the
 *  watcher reported before this view's listener could hear it, so an unchecked
 *  one gets the refresh that change's event would have requested (TRUNK-494).
 *  The listener hears every change after that, so later graphs need none. */
function markGraphReady(response: GraphResponse): void {
	if (!graphReady && !response.checked) graphRefresh.request();
	graphReady = true;
}

/** Until the first graph or its failure arrives there is nothing to show but
 *  the wait: a page can be held back by the stored ref visibility read, and the
 *  uncommitted changes row alone would read as a repository with no history. */
const awaitingFirstGraph = $derived(!graphReady && error === null);

/** The width the rows lay their cells out in, 0 until the list is measured. */
let rowWidth = $state(0);

$effect(() => {
	const list = containerRef;
	if (!list) return;

	const observer = new ResizeObserver(([entry]) => {
		rowWidth = entry.contentRect.width - 2 * TABLE_INSET_X;
	});
	observer.observe(list);

	return () => observer.disconnect();
});

const columns = new GraphColumns({
	repository: () => repoPath,
	commits: () => commits,
	laneCount: () => maxColumns,
	rowWidth: () => rowWidth,
});
const pans = new ColumnPans({
	columns,
	laneCount: () => maxColumns,
	viewport: () => (listRef ? listViewport() : null),
	messageHeader: () =>
		containerRef?.querySelector<HTMLElement>(
			"[data-testid=column-header] > [data-column=message]",
		) ?? null,
	trackRows() {
		void displayItems;
		void columns.widths;
		void rowWidth;
	},
});

let stashOids = $state<Set<string>>(new Set());

interface SearchQuery {
	readonly path: string;
	readonly text: string;
	readonly wantsFirstMatch: () => boolean;
}

interface SearchRead {
	readonly query: SearchQuery;
	readonly revision: number;
}

let searchOpen = $state(false);
let searchText = $state("");
let searchQuery = $state.raw<SearchQuery>();
let searchActivation = $state.raw<{ readonly query: SearchQuery }>();
let pendingSearch = $state.raw<SearchRead>();
let searchAnswer = $state.raw<{
	readonly read: SearchRead;
	readonly results: readonly SearchResult[];
}>();
let searchCurrentIndex = $state(0);
let pendingMatchStep: { index: number; isCurrent: () => boolean } | undefined;

const lastSearchAnswer = $derived(
	searchQuery?.path === repoPath && searchAnswer?.read.query === searchQuery
		? searchAnswer
		: undefined,
);
const graphCurrentForSearch = $derived(
	cachedGraphRevision === undefined || cachedGraphRevision <= graphRevision,
);
const searchResults = $derived(
	tabActive &&
		graphCurrentForSearch &&
		lastSearchAnswer?.read.revision === graphRevision
		? lastSearchAnswer.results
		: undefined,
);
// While revalidating, the old order only interprets Next and Previous. Their
// target must appear in the new answer before it can select or scroll.
const stepResults = $derived(
	searchResults ??
		(pendingSearch && tabActive && graphCurrentForSearch
			? lastSearchAnswer?.results
			: undefined),
);
const searchMatchOids = $derived(new Set(searchResults?.map((r) => r.oid)));
const searchCurrentOid = $derived(
	searchResults?.[searchCurrentIndex]?.oid ?? null,
);
const searchDimmingActive = $derived(searchMatchOids.size > 0);

// Review selection state. The shared rune owns the reviews: one reviews-changed
// subscription, one membership Set for every surface. There is no session state
// any more — the rail follows the ACTIVE REVIEW's commit set, and the review
// gestures are always available because a gesture with no active review creates
// one (this is NOT the panel-open flag, A1).
const reviewOids = $derived(reviewComments?.oids ?? EMPTY_OIDS);
// Transient range base, set by "Set as review base", cleared after the
// range is added or cancelled, and whenever the active review changes.
let pendingBase = $state<string | null>(null);

async function loadStashMap() {
	const path = repoPath;
	try {
		const stashes = await safeInvoke<StashEntry[]>("list_stashes", {
			path,
		});
		if (!graphActive || path !== repoPath) return;
		stashOids = new Set(stashes.map((stash) => stash.oid));
	} catch {
		if (graphActive && path === repoPath) stashOids = new Set();
	}
}

const stashMapRefresh = createCoalescedTask(scheduler, loadStashMap);

let form = $state.raw<FormRequest | null>(null);

const loadedHead = $derived(commits.find((c) => c.is_head));
const checkedOutBranch = $derived(
	loadedHead === undefined
		? headBranch
		: loadedHead.refs.find((r) => r.ref_type === "LocalBranch" && r.is_head)
				?.short_name,
);

function handleRowContextMenu(e: MouseEvent, commit: GraphCommit) {
	e.preventDefault();
	if (commit.is_stash) {
		if (stashOids.has(commit.oid)) void showStashMenu(repoPath, commit);
		return;
	}

	void showCommitMenu(commit, {
		repoPath,
		commits,
		head: checkedOutBranch,
		selected: selectedCommitOid ?? null,
		inReview: (oid) => reviewOids.has(oid),
		rangeBase: {
			oid: pendingBase,
			set: (oid) => {
				pendingBase = oid;
			},
		},
		compare: (base, target) => {
			scrollSequence += 1;
			oncomparecommits?.(base, target);
		},
		openMessageEditor: onopenmessageeditor,
		openRebaseEditor: onopenrebaseeditor,
		ask: openForm,
	});
}

function handleRefContextMenu(e: MouseEvent, ref: GraphRef) {
	e.preventDefault();
	e.stopPropagation();
	void showRefMenu(ref, {
		repoPath,
		head: checkedOutBranch,
		remoteState,
		openMessageEditor: onopenmessageeditor,
		openRebaseEditor: onopenrebaseeditor,
		ask: openForm,
	});
}

function handleRefDoubleClick(e: MouseEvent, ref: GraphRef) {
	e.preventDefault();
	e.stopPropagation();
	void checkOutRef(repoPath, ref);
}

const refPointer: RefPointer = {
	openMenu: handleRefContextMenu,
	checkOut: handleRefDoubleClick,
	onfocus: keepFocusOnList,
};

function openForm(request: FormRequest) {
	form = request;
}

function submitForm({ onsubmit }: FormRequest, values: Record<string, string>) {
	form = null;
	void onsubmit(values);
}

const displayItems = $derived(withWipRow(commits, wipCount, wipMessage));

// Report the display list + pagination state whenever they change (loadMore
// extending the tail included, since it replaces `commits`), so the parent can
// derive commit nav itself.
$effect(() => {
	oncommitschange?.(displayItems, hasMore);
});

/** Row the pointer is over, for the lane's branch name. Naming a branch is a
 *  property of the hovered commit, so it needs no viewport state. */
let hoveredRow = $state<number | null>(null);

// A press on a row, a pill or a ref of the hover list would leave focus there.
// A row unmounts once it scrolls out of the rendered window, taking focus and the
// arrow keys with it, and a pill takes no key, so the list takes it.
function keepFocusOnList() {
	containerRef?.focus();
}

// One reader follows the latest rendered window. Missing OIDs are attempted
// once per revision/activation so an unreadable row cannot starve later rows.
async function readVisibleStats() {
	while (
		graphActive &&
		tabActive &&
		columns.visibilityResolved &&
		columns.visible.diff
	) {
		const wipRows = wipCount > 0 ? 1 : 0;
		const start = Math.max(0, renderedStart - wipRows);
		const end = Math.min(commits.length, Math.max(0, renderedEnd - wipRows));
		let first = start;
		while (
			first < end &&
			(commitStats.has(commits[first].oid) ||
				attemptedStats.has(commits[first].oid))
		)
			first++;
		if (first >= end) return;

		let stop = first + 1;
		while (
			stop < Math.min(end, first + 32) &&
			!commitStats.has(commits[stop].oid) &&
			!attemptedStats.has(commits[stop].oid)
		)
			stop++;

		const count = stop - first;
		const revision = graphRevision;

		for (const commit of commits.slice(first, first + count))
			attemptedStats.add(commit.oid);
		try {
			const stats = await safeInvoke<Record<string, DiffStat>>(
				"get_commit_stats",
				{
					path: repoPath,
					offset: first,
					count,
					revision,
				},
			);
			if (!graphActive || revision !== graphRevision) return;

			const next = new Map(commitStats);
			for (const [oid, stat] of Object.entries(stats)) next.set(oid, stat);

			commitStats = next;
		} catch (error) {
			if (!graphActive) return;

			if (isTrunkError(error) && error.code === "graph_changed") {
				requestRead(cachedGraphRefresh);
				return;
			}

			throw error;
		}
	}
}

const visibleStatsRefresh = createCoalescedTask(scheduler, readVisibleStats);

// WIP row stat (uncached, recomputed each refresh). Gated only on column
// visibility and active tab — NOT on wipCount: repo-changed bumps refreshSignal synchronously
// but refreshes wipCount via an async get_dirty_counts, so wipCount still reads
// 0 during a clean→dirty refresh. The working tree is already in its new state,
// so get_wip_diff_stats returns the correct value; when wipCount catches up and
// the WIP row appears, its stat is already loaded.
async function readWipStats() {
	if (!graphActive || !tabActive) return;
	if (!columns.visibilityResolved || !columns.visible.diff) {
		wipDiffStat = undefined;
		return;
	}
	try {
		const stat = await safeInvoke<DiffStat>("get_wip_diff_stats", {
			path: repoPath,
		});
		// Drop the response if a newer fetch won (rapid working-tree edits) or the
		// column was toggled off in flight — honor "hidden column does zero work",
		// matching the visible history reader.
		if (!graphActive || !columns.visible.diff) return;
		wipDiffStat = stat;
	} catch {
		if (graphActive) wipDiffStat = undefined;
	}
}

const wipStatsRefresh = createCoalescedTask(scheduler, readWipStats);

function requestWipStats(): void {
	requestRead(wipStatsRefresh);
}

onDestroy(() => {
	graphActive = false;
	wipStatsRefresh.dispose();
	stashMapRefresh.dispose();
	visibleStatsRefresh.dispose();
});

/** Joins the page in flight or starts one at the current offset. A visible
 *  target below that page extends it, with up to a page of context. */
function loadMore(through?: string): PageRequest | undefined {
	// Blocks every caller -- the mount effect below, VirtualList's own
	// infinite-scroll trigger (which fires immediately on an empty first render,
	// independent of that effect), and scrollToOid -- until BranchSidebar's
	// stored-visibility read has resolved and the view's repo-changed listener is
	// registered. Otherwise this pages against open_repo's unfiltered default,
	// which is the paint TRUNK-128 fixed, or reads a graph whose next change no
	// listener hears (TRUNK-494).
	if (!graphActive || !pagesReadable || !hasMore) return;
	if (pendingPage) return pendingPage;

	error = null;
	pendingPage = { through, result: fetchPage(through) };
	return pendingPage;
}

/** A shared jump that finds no row leaves the ordinary page still to load. */
async function loadNextPage(): Promise<void> {
	let page = loadMore();
	while ((await page?.result) === "target_absent") page = loadMore();
}

async function fetchPage(through: string | undefined): Promise<PageResult> {
	let seq = refreshSeq;
	try {
		// The replacement is already available in the cache. Wait for its prefix
		// before choosing an offset and revision for another page.
		while (depthRecovery) await depthRecovery.result;
		if (!graphActive) return "stale";
		if (!hasMore) return "target_absent";

		seq = refreshSeq;
		const response = await safeInvoke<GraphResponse | null>(
			"get_commit_graph",
			{
				path: repoPath,
				offset,
				...(offset > 0 ? { revision: graphRevision } : {}),
				...(through === undefined ? {} : { through }),
			},
		);
		// Drop it rather than append: these rows were laid out under the old
		// graph, and offset now indexes the new one. The viewport re-triggers a
		// load for whatever it still needs.
		if (!graphActive || seq !== refreshSeq) return "stale";
		if (response === null) return "target_absent";

		graphRevision = response.revision;
		markGraphReady(response);
		commits = commits.concat(response.commits);
		maxColumns = response.max_columns;
		columns.measure(response.commits);
		offset += response.commits.length;
		if (response.commits.length < BATCH) hasMore = false;
		return "appended";
	} catch (e) {
		// A page that failed for the graph we no longer show is not this graph's
		// error, and reporting it would bury the rebuilt view under a stale bar.
		if (!graphActive || seq !== refreshSeq) return "stale";
		if (isTrunkError(e) && e.code === "graph_changed") {
			await cachedGraphRefresh.run();
			return "stale";
		}
		error = errorMessage(e, "Failed to load commits");
		return "failed";
	} finally {
		// Release the slot in the same turn as the append so effects observing
		// the new rows can start another page.
		if (graphActive) pendingPage = undefined;
	}
}

/** Scroll the graph to center the row for the given OID.
 * Loads additional history batches if the commit is not yet loaded.
 * Called from App.svelte via bind:this (GRAPH-03). */
export async function scrollToOid(
	oid: string,
	isStillRequested: () => boolean = () => true,
): Promise<void> {
	const sequence = ++scrollSequence;
	const isCurrent = () =>
		graphActive && sequence === scrollSequence && isStillRequested();
	if (!isCurrent()) return;

	let idx = displayItems.findIndex((c) => c.oid === oid);

	let attempts = 0;
	while (idx < 0 && attempts < PAGE_ATTEMPT_BUDGET) {
		const page = loadMore(oid);
		if (!page) return;

		const result = await page.result;
		if (!isCurrent()) return;

		await tick();
		if (!isCurrent()) return;

		idx = displayItems.findIndex((c) => c.oid === oid);
		if (result === "failed" || result === "stale") attempts += 1;
		else if (page.through === oid) break;
	}

	if (!isCurrent() || idx < 0 || !listRef) return;

	// VirtualList has no 'center' alignment, so the offset is computed here.
	const viewport = listViewport();
	if (viewport) {
		viewport.scrollTo({
			top: centredRowTop(idx, {
				rowHeight: svgRowHeight,
				viewportHeight: viewport.clientHeight,
			}),
			behavior: "smooth",
		});
	} else {
		// Fallback: use VirtualList's scroll with 'auto' alignment
		await listRef.scroll({ index: idx, smoothScroll: true, align: "auto" });
	}
}

/** How many rows are loaded, so a rebuild can answer with the same depth rather
 *  than replacing the list with page one. Called from RepoView via bind:this. */
export function loadedRows(): number {
	return offset;
}

/** Forgets the revision of the graph shown, so the next one read is adopted
 *  whatever its number: the server that replaced the one that answered numbers
 *  its graphs from its own start. Called from RepoView via bind:this. */
export function forgetRevision(): void {
	graphRevision = 0;
}

/** Adopts the prefix returned by a visibility change. */
export function showGraph(response: GraphResponse): void {
	void applyGraph(response);
	requestWipStats();
}

function applyGraph(
	response: GraphResponse,
	requestedDepth = BATCH,
	readSequence = refreshSeq,
) {
	// A visibility command and a refresh can return in either order. The
	// backend revision orders their snapshots, including a prefix still being
	// expanded. The request sequence breaks ties within the same revision.
	const newest = Math.max(graphRevision, depthRecovery?.revision ?? 0);
	if (
		!graphActive ||
		response.revision < newest ||
		(response.revision === newest && readSequence !== refreshSeq)
	)
		return;

	const depth = offset;
	const received = response.commits.length;
	const reachedEnd = received < Math.max(BATCH, requestedDepth);
	if (received >= depth || reachedEnd) {
		replaceGraph(response, requestedDepth);
		return;
	}

	// A page landed after the replacement's depth was chosen. Stop appending
	// old pages and get one complete prefix from the cache before painting it.
	const seq = ++refreshSeq;
	const recovery = recoverGraphDepth(response, depth, seq).finally(() => {
		if (depthRecovery?.result === recovery) depthRecovery = undefined;
	});
	depthRecovery = {
		revision: response.revision,
		sequence: seq,
		result: recovery,
	};
	return recovery;
}

async function recoverGraphDepth(
	response: GraphResponse,
	depth: number,
	seq: number,
): Promise<void> {
	let expanded: GraphResponse;
	try {
		expanded = await readCachedPrefix(depth);
	} catch (e) {
		if (!graphActive || depthRecovery?.sequence !== seq) return;
		replaceGraph(response, BATCH);
		error = errorMessage(e, "Failed to load commits");
		return;
	}
	if (!graphActive || depthRecovery?.sequence !== seq) return;

	// Sample at installation, so a scroll or jump while either read was in
	// flight owns the viewport. The row may have moved in the new graph.
	const viewport = listViewport();
	const top = viewport?.scrollTop ?? 0;
	const index = Math.floor(top / svgRowHeight);
	const anchor = displayItems[index]?.oid;
	const navigation = scrollSequence;

	replaceGraph(expanded, depth);
	if (!viewport || !anchor || top === 0) return;

	const newIndex = displayItems.findIndex((row) => row.oid === anchor);
	if (newIndex < 0 || newIndex === index) return;

	const installed = refreshSeq;
	await tick();
	if (
		graphActive &&
		installed === refreshSeq &&
		navigation === scrollSequence &&
		viewport.scrollTop === top
	) {
		viewport.scrollTo({ top: top + (newIndex - index) * svgRowHeight });
	}
}

function replaceGraph(response: GraphResponse, requestedDepth: number): void {
	depthRecovery = undefined;
	refreshSeq += 1;
	graphRevision = response.revision;
	markGraphReady(response);
	// Swap data atomically -- old data stays visible until this assignment
	commits = response.commits;
	maxColumns = response.max_columns;
	columns.remeasure(response.commits);
	offset = response.commits.length;
	hasMore = response.commits.length >= Math.max(BATCH, requestedDepth);
	error = null;
	// Keep immutable stats for rows still loaded, and read stats only for missing OIDs.
	const loadedOids = new Set(response.commits.map((commit) => commit.oid));
	commitStats = new Map(
		[...commitStats].filter(([oid]) => loadedOids.has(oid)),
	);
	attemptedStats = new Set();
}

function requestRead(task: CoalescedTask) {
	if (refreshImmediately) {
		void task
			.run()
			.catch((error: unknown) => console.error("Graph refresh failed", error));
	} else task.request();
}

async function readCachedGraph() {
	const seq = ++refreshSeq;
	const depth = offset;
	try {
		const response = await readCachedPrefix(depth);
		await applyGraph(response, depth, seq);
	} catch (e) {
		if (!graphActive || seq !== refreshSeq) return;
		if (failedForNoConnection(e)) return;

		error = errorMessage(e, "Failed to load commits");
	}
}

function readCachedPrefix(depth: number) {
	return safeInvoke<GraphResponse>("get_commit_graph", {
		path: repoPath,
		offset: 0,
		loaded: depth,
	});
}

const cachedGraphRefresh = createCoalescedTask(scheduler, readCachedGraph);
onDestroy(() => cachedGraphRefresh.dispose());

$effect(() => {
	if (
		!graphReady ||
		!tabActive ||
		!refVisibilityResolved ||
		cachedGraphRevision === undefined
	)
		return;
	const revision = cachedGraphRevision;
	untrack(() => {
		if (revision > graphRevision) requestRead(cachedGraphRefresh);
	});
});

$effect(() => {
	if (wipRefreshSignal !== undefined && wipRefreshSignal > 0) {
		untrack(() => {
			requestWipStats();
			requestRead(stashMapRefresh);
		});
	}
});

async function refreshGraph() {
	const seq = ++refreshSeq;
	const generation = refreshSignal ?? 0;
	const depth = offset;
	const worktree = Promise.all([wipStatsRefresh.run(), stashMapRefresh.run()]);
	try {
		const response = await safeInvoke<GraphResponse>("refresh_commit_graph", {
			path: repoPath,
			loaded: depth,
		});
		// The backend rejects retained captures. This success consumes only the
		// generation it started with, even if the graph pane has since unmounted.
		onrefreshconsumed?.(generation);
		await applyGraph(response, depth, seq);
	} catch (e) {
		if (!graphActive || seq !== refreshSeq) return;
		if (failedForNoConnection(e)) return;

		error = errorMessage(e, "Failed to load commits");
		// Keep old commits visible on error -- do NOT clear
	} finally {
		await worktree;
	}
}

const graphRefresh = createCoalescedTask(scheduler, refreshGraph);
onDestroy(() => graphRefresh.dispose());

// Waits on the parent's ref-visibility resolution before the first page load, so
// this never paints against open_repo's unfiltered default -- the backend has
// nothing stored for a path it has not seen yet, and BranchSidebar's read of the
// persisted set is an independent sibling effect with no ordering against this
// one otherwise (TRUNK-128). It waits on the view's repo-changed listener too, so
// a change reported after this read always reaches the graph (TRUNK-494).
$effect(() => {
	if (!pagesReadable) return;
	untrack(async () => {
		await loadNextPage();
		await stashMapRefresh.run();
		// Diff stats (visible rows + WIP) are driven by the visibility-resolution effect
		// below, so the column does zero stat work until the persisted visibility
		// is known.
	});
});

let readyReported = false;
$effect(() => {
	if (readyReported || loading || awaitingFirstGraph) return;
	readyReported = true;
	untrack(() => {
		void tick().then(() => {
			if (graphActive) onready?.();
		});
	});
});

// Persisted visibility, activation, data and the virtual list's measured range
// drive stats. Background tabs and hidden columns do not start requests.
$effect(() => {
	if (!columns.visibilityResolved) return;
	const active = tabActive && columns.visible.diff;
	void renderedStart;
	void renderedEnd;
	void commits.length;
	void wipCount;
	untrack(() => {
		if (active && !statsWereActive) {
			attemptedStats = new Set();
			requestWipStats();
		}
		statsWereActive = active;
		if (active) requestRead(visibleStatsRefresh);
	});
});

// Clear the transient range base whenever the active review changes — the base
// names a commit in one review's set and means nothing in another's.
$effect(() => {
	void reviewComments?.activeReviewId;
	pendingBase = null;
});

// A repo-changed refresh (the file watcher, or a BranchSidebar action) reads the
// same backend snapshot open_repo does, so it is exposed to the identical
// unfiltered-default race this file's other gates close: a refresh that lands in
// the window before BranchSidebar's stored-visibility read resolves would repaint
// the hidden refs right back in. Waiting on refVisibilityResolved here means a
// refresh signalled during that window fires the moment the gate opens, rather
// than running unfiltered now or being dropped.
$effect(() => {
	if (!refVisibilityResolved) return;
	const generation = refreshSignal;
	untrack(() => {
		if (generation !== undefined && generation > consumedRefreshSignal)
			requestRead(graphRefresh);
	});
});

$effect(() => {
	// Only scroll once per mount (scrolledToHead guards against re-firing)
	if (scrolledToHead) return;
	if (!listRef) return;
	if (displayItems.length === 0) return;

	// in_head_chain, not is_head: a detached HEAD (mid-rebase, or after checking
	// out a sha) carries no is_head row, and the fallback below would then page
	// the entire history looking for one.
	const headIdx = displayItems.findIndex((c) => c.in_head_chain);
	if (headIdx >= 0) {
		scrolledToHead = true;
		tick().then(() => {
			const viewport = listViewport();
			if (viewport) {
				viewport.scrollTo({
					top: openingScrollTop(headIdx, {
						rowHeight: svgRowHeight,
						viewportHeight: viewport.clientHeight,
					}),
				});
			} else {
				void listRef?.scroll({
					index: headIdx,
					smoothScroll: false,
					align: "top",
				});
			}
		});
	} else if (untrack(() => hasMore)) {
		// HEAD not in current batch -- load the next batch so the effect re-fires with more commits.
		// untrack prevents hasMore from creating a reactive dependency here.
		untrack(() => void loadNextPage());
	} else {
		scrolledToHead = true;
	}
});

let searchBar = $state<SearchBar | null>(null);
export function openFind() {
	if (!tabActive) return;

	if (searchOpen) searchBar?.focusQuery();
	else searchOpen = true;
}

$effect(() => {
	const query = searchQuery;
	if (!tabActive || !query || query.path !== repoPath) return;

	// A graph replacement only changes the revision to read. Each tab return
	// starts a new activation so a scroll from the previous one stays canceled.
	const activate = () => {
		searchActivation = { query };
	};
	const timer = untrack(() => lastSearchAnswer)
		? undefined
		: setTimeout(activate, 200);
	if (timer === undefined) activate();
	return () => {
		clearTimeout(timer);
		searchActivation = undefined;
		pendingMatchStep = undefined;
	};
});

$effect(() => {
	const query = searchActivation?.query;
	const revision = graphRevision;
	if (
		!tabActive ||
		!graphReady ||
		!graphCurrentForSearch ||
		!query ||
		query !== searchQuery ||
		query.path !== repoPath ||
		untrack(() => searchResults !== undefined)
	)
		return;

	const read = { query, revision };
	pendingSearch = read;
	void readSearch(read);
	return () => {
		if (pendingSearch === read) pendingSearch = undefined;
	};
});

function isCurrentSearch(read: SearchRead): boolean {
	return (
		graphActive &&
		tabActive &&
		graphCurrentForSearch &&
		pendingSearch === read &&
		searchQuery === read.query &&
		repoPath === read.query.path &&
		graphRevision === read.revision
	);
}

async function readSearch(read: SearchRead): Promise<void> {
	const response = await safeInvoke<readonly SearchResult[]>("search_commits", {
		path: read.query.path,
		query: read.query.text,
		revision: read.revision,
	}).then(
		(results) => ({ results }),
		(error: unknown) => ({ error }),
	);
	if (!isCurrentSearch(read)) return;

	if ("error" in response) {
		if (
			isTrunkError(response.error) &&
			response.error.code === "graph_changed"
		) {
			await cachedGraphRefresh.run();
			if (!isCurrentSearch(read)) return;
		} else {
			reportErrorToast(response.error, "Could not search commits");
		}
		pendingSearch = undefined;
		pendingMatchStep = undefined;
		return;
	}

	pendingSearch = undefined;
	const step = pendingMatchStep;
	pendingMatchStep = undefined;
	const previous = lastSearchAnswer;
	const { results } = response;
	const steppedOid = step?.isCurrent()
		? previous?.results[step.index]?.oid
		: undefined;
	const steppedIndex = results.findIndex(({ oid }) => oid === steppedOid);
	const currentOid = previous?.results[searchCurrentIndex]?.oid;
	const currentIndex = results.findIndex(({ oid }) => oid === currentOid);
	searchAnswer = { read, results };
	searchCurrentIndex =
		steppedIndex >= 0
			? steppedIndex
			: currentIndex >= 0
				? currentIndex
				: Math.max(0, Math.min(searchCurrentIndex, results.length - 1));
	const match = results[searchCurrentIndex];
	if (
		match &&
		(steppedIndex >= 0 || (!previous && read.query.wantsFirstMatch()))
	)
		selectSearchResult(match.oid);
}

function snapshotSearchNavigation(): () => boolean {
	const sequence = scrollSequence;
	const isParentCurrent = snapshotNavigationIntent?.();

	return () => sequence === scrollSequence && (isParentCurrent?.() ?? true);
}

function selectSearchResult(oid: string) {
	const activation = searchActivation;
	const answer = searchAnswer;
	(oncommitnavigate ?? oncommitselect)?.(oid);
	const isParentCurrent = snapshotNavigationIntent?.();
	void scrollToOid(
		oid,
		() =>
			searchActivation === activation &&
			searchAnswer === answer &&
			searchCurrentOid === oid &&
			(isParentCurrent?.() ?? true),
	);
}

function handleSearchQueryChange(query: string) {
	searchText = query;
	searchAnswer = undefined;
	searchCurrentIndex = 0;
	const trimmed = query.trim();
	searchQuery = trimmed
		? {
				path: repoPath,
				text: trimmed,
				wantsFirstMatch: snapshotSearchNavigation(),
			}
		: undefined;
}

function stepSearch(direction: -1 | 1) {
	if (!stepResults?.length) return;

	const step = pendingMatchStep;
	const from = step?.isCurrent() ? step.index : searchCurrentIndex;
	const index = (from + direction + stepResults.length) % stepResults.length;
	if (searchResults) {
		searchCurrentIndex = index;
		selectSearchResult(searchResults[index].oid);
	} else {
		pendingMatchStep = { index, isCurrent: snapshotSearchNavigation() };
	}
}

function handleSearchClose() {
	searchOpen = false;
	handleSearchQueryChange("");
	containerRef?.focus();
}

function handleRowSelect(oid: string, mods?: SelectModifiers) {
	scrollSequence += 1;
	if (oid === "__wip__") onWipClick?.();
	else oncommitselect?.(oid, mods);
}

function rowsPerPage(): number {
	const height = listViewport()?.clientHeight ?? 0;
	return Math.max(1, Math.floor(height / svgRowHeight) - 1);
}

function handleKeydown(e: KeyboardEvent) {
	const chord = keyChord(e);
	if (!isGraphKey(chord)) return;
	if (focusInEditable(document.activeElement)) return;

	e.preventDefault();

	const items = displayItems;
	if (items.length === 0) return;

	// With no commit selected the staging panel shows the uncommitted changes, so
	// their row, which leads the list, is where the keys start from.
	const wipLeads = items[0]?.oid === "__wip__";
	const currentIdx =
		!navigationCommitOid && wipLeads
			? 0
			: items.findIndex((c) => c.oid === navigationCommitOid);

	const nextIdx = graphKeyTarget(
		chord,
		currentIdx,
		items.length,
		rowsPerPage(),
	);
	if (nextIdx === null) return;

	const commit = items[nextIdx];
	const sequence = ++scrollSequence;
	if (commit.oid === "__wip__") {
		onWipClick?.();
	} else {
		(oncommitnavigate ?? oncommitselect)?.(commit.oid);
	}

	tick().then(() => {
		if (sequence !== scrollSequence) return;

		const row = containerRef?.querySelector(
			`[data-original-index="${nextIdx}"]`,
		);
		if (row) {
			row.scrollIntoView({ block: "nearest" });
		} else {
			void listRef?.scroll({
				index: nextIdx,
				smoothScroll: false,
				align: "nearest",
			});
		}
	});
}

// Auto-focus the container on mount so keyboard nav works immediately, and again
// when the list comes back from under a diff or another tab. A list another pane
// covers takes no focus, which that pane's keys would otherwise lose.
$effect(() => {
	if (containerRef && tabActive) {
		tick().then(() => {
			if (
				tabActive &&
				(document.activeElement === document.body ||
					document.activeElement === null)
			) {
				containerRef?.focus();
			}
		});
	}
});
</script>

<div
	class="keyed-list repo-rows h-full overflow-hidden flex flex-col bg-surface outline-none"
	class:author-avatar-only={!authorShowsName(
		columns.widths.author,
		measureTextWidth,
	)}
	style:--column-ref-width="{columns.widths.ref}px"
	style:--column-graph-width="{columns.widths.graph}px"
	style:--column-diff-width="{columns.widths.diff}px"
	style:--column-author-width="{columns.widths.author}px"
	style:--column-date-width="{columns.widths.date}px"
	style:--column-sha-width="{columns.widths.sha}px"
	tabindex="0"
	role="listbox"
	aria-multiselectable="true"
	bind:this={containerRef}
	onkeydown={handleKeydown}
	oncontextmenu={(e) => void header?.openMenu(e)}
>
	<GraphHeader
		bind:this={header}
		{columns}
		syncScroll={syncTableScroll}
		onrefit={(column) => {
			if (column === "graph") pans.showGraphStart();
		}}
	/>

	<!-- Content area (grows to fill remaining space) -->
	<div class="flex-1 overflow-hidden relative" onwheel={(e) => pans.pan(e)}>
		{#if searchOpen}
			<SearchBar
				bind:this={searchBar}
				query={searchText}
				currentIndex={searchCurrentIndex}
				totalMatches={stepResults?.length ?? 0}
				searching={searchResults === undefined}
				onquerychange={handleSearchQueryChange}
				onnext={() => stepSearch(1)}
				onprev={() => stepSearch(-1)}
				onclose={handleSearchClose}
			/>
		{/if}

		{#if commits.length === 0 && (loading || awaitingFirstGraph)}
			<GraphSkeleton rows={SKELETON_COUNT} inset />
		{:else if commits.length === 0 && error}
			<!-- Initial load error -->
			<div class="error-banner m-4 rounded px-4 py-3 text-body">
				{error}
			</div>
		{:else}
			{#snippet graphOverlay(height: number, firstRow: number, lastRow: number)}
				<GraphOverlay
					rows={displayItems}
					laneCount={maxColumns}
					{columns}
					{pans}
					rowHeight={svgRowHeight}
					{height}
					{firstRow}
					{lastRow}
					{hoveredRow}
					dimmed={searchDimmingActive}
					pointer={refPointer}
				/>
			{/snippet}

			<VirtualList
				bind:this={listRef}
				items={displayItems}
				defaultEstimatedItemHeight={ROW_HEIGHT}
				bind:measuredItemHeight={svgRowHeight}
				onLoadMore={() => void loadNextPage()}
				onrangechange={(start, end) => {
					renderedStart = start;
					renderedEnd = end;
				}}
				loadMoreThreshold={50}
				{hasMore}
				overlaySnippet={graphOverlay}
				minContentWidth={columns.tableMinWidth + 2 * TABLE_INSET_X}
			>
				{#snippet renderItem(commit, index)}
					<CommitRow
						{commit}
						onselect={handleRowSelect}
						oncontextmenu={handleRowContextMenu}
						onenter={() => (hoveredRow = index)}
						onleave={() => (hoveredRow = null)}
						onfocus={keepFocusOnList}
						columnVisibility={columns.visible}
						selected={commit.oid === "__wip__"
							? uncommittedChangesShown
							: commit.oid === navigationCommitOid ||
								compareOids.has(commit.oid)}
						rowHeight={ROW_HEIGHT}
						isSearchMatch={searchMatchOids.has(commit.oid)}
						isCurrentMatch={commit.oid === searchCurrentOid}
						isSearchActive={searchDimmingActive}
						inSession={reviewOids.has(commit.oid)}
						isPendingBase={pendingBase === commit.oid}
						commentCount={commentCountFor(commit.oid)}
						commentTally={commentTallyFor(commit.oid)}
						wipStats={commit.oid === "__wip__" ? wipStats : undefined}
						onfocusdraftsummary={commit.oid === "__wip__"
							? onFocusDraftSummary
							: undefined}
						draftSummaryFocused={commit.oid === "__wip__" &&
							draftSummaryFocused}
						diffStat={commit.oid === "__wip__"
							? wipDiffStat
							: commitStats.get(commit.oid)}
						messageScrollX={pans.messageOffset}
					/>
				{/snippet}
			</VirtualList>

			<!-- Mid-scroll skeleton (more commits loading) -->
			{#if loading && commits.length > 0}
				<GraphSkeleton rows={PAGE_SKELETON_COUNT} />
			{/if}

			<!-- Mid-scroll error + retry -->
			{#if error && commits.length > 0}
				<div class="flex items-center gap-3 px-4 py-2">
					<span class="error-text text-body">{error}</span>
					<Button onclick={() => void loadNextPage()}>Retry</Button>
				</div>
			{/if}
		{/if}
	</div>
</div>

{#if form}
	{@const request = form}
	<InputDialog
		title={request.title}
		confirmLabel={request.confirmLabel}
		fields={request.fields}
		onsubmit={(values) => submitForm(request, values)}
		oncancel={() => (form = null)}
	/>
{/if}

<style>
/* Each sized column is one width, set on the list root and read here by the
   header cell and the row cell alike, so neither can keep a width of its own. */
[role="listbox"] :global([data-column="ref"]) {
	width: var(--column-ref-width);
}
[role="listbox"] :global([data-column="graph"]) {
	width: var(--column-graph-width);
}
[role="listbox"] :global([data-column="diff"]) {
	width: var(--column-diff-width);
}
[role="listbox"] :global([data-column="author"]) {
	width: var(--column-author-width);
}
[role="listbox"] :global([data-column="date"]) {
	width: var(--column-date-width);
}
[role="listbox"] :global([data-column="sha"]) {
	width: var(--column-sha-width);
}
/* Hidden rather than removed, so the name still overruns its cell and the
   avatar's hover still names the author. */
.author-avatar-only :global([data-author-name]) {
	visibility: hidden;
}
/* GRAPH-01: visible padding above first and below last commit row */
:global(.virtual-list-viewport) {
	padding-top: var(--space-2);
	padding-bottom: var(--space-2);
	box-sizing: border-box;
}
.error-banner {
	background: var(--color-danger-bg);
	border: 1px solid var(--color-danger-border);
	color: var(--color-danger);
}
.error-text {
	color: var(--color-danger);
}
</style>
