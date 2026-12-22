<script lang="ts">
import { onDestroy, tick, untrack } from "svelte";
import { ROW_HEIGHT } from "../lib/chrome-heights.js";
import {
	type CoalescedTask,
	createCoalescedTask,
} from "../lib/coalesced-task.js";
import { ColumnPans } from "../lib/column-pans.svelte.js";
import { authorShowsName } from "../lib/column-widths.js";
import type { RebasePreviewTarget } from "../lib/command-arguments.js";
import type { GraphCommit, GraphResponse } from "../lib/command-replies.js";
import { showCommitMenu, showStashMenu } from "../lib/commit-menu.js";
import type { SelectModifiers } from "../lib/compare-select.js";
import type { FormRequest } from "../lib/form-request.js";
import { GraphColumns } from "../lib/graph-columns.svelte.js";
import { TABLE_INSET_X } from "../lib/graph-constants.js";
import { GraphDiffStats } from "../lib/graph-diff-stats.svelte.js";
import { graphKeyTarget, isGraphKey } from "../lib/graph-keys.js";
import { GraphPages } from "../lib/graph-pages.svelte.js";
import { type GraphList, GraphScroller } from "../lib/graph-scroller.svelte.js";
import { GraphSearch } from "../lib/graph-search.svelte.js";
import { safeInvoke } from "../lib/invoke.js";
import { focusInEditable, keyChord } from "../lib/keyboard.js";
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
import type { ReviewTally, WipStats } from "../lib/types.js";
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
// Derived, so an update from the parent that changes neither flag starts no page.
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

/** Stand-ins for the rows of the first page, and under the loaded rows for the
 *  ones of the next. */
const SKELETON_COUNT = 10;
const PAGE_SKELETON_COUNT = 3;
/** Stands in for the session membership Set when no comments rune is supplied. */
const EMPTY_OIDS: ReadonlySet<string> = new Set();

let containerRef = $state<HTMLDivElement | null>(null);
let header = $state<GraphHeader | null>(null);
let listRef = $state<GraphList | null>(null);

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

let mounted = true;
onDestroy(() => {
	mounted = false;
});

function requestRead(task: CoalescedTask) {
	if (refreshImmediately) {
		void task
			.run()
			.catch((error: unknown) => console.error("Graph refresh failed", error));
	} else task.request();
}

const pages: GraphPages = new GraphPages({
	repository: () => repoPath,
	readable: () => pagesReadable,
	request: requestRead,
	notification: () => refreshSignal ?? 0,
	notificationAnswered: (generation) => onrefreshconsumed?.(generation),
	readWorktree: (): Promise<unknown> =>
		Promise.all([stats.readWorktree(), stashMapRefresh.run()]),
	appended: (commits) => columns.measure(commits),
	replaced(commits) {
		columns.remeasure(commits);
		stats.keepOnly(commits);
	},
	confirmed: () => stats.askAgain(),
	holdPlace: () => scroller.holdPlace(),
});
const displayItems = $derived(withWipRow(pages.commits, wipCount, wipMessage));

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
	commits: () => pages.commits,
	laneCount: () => pages.laneCount,
	rowWidth: () => rowWidth,
});
const pans = new ColumnPans({
	columns,
	laneCount: () => pages.laneCount,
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

const stats = new GraphDiffStats({
	repository: () => repoPath,
	pages,
	columns,
	tabActive: () => tabActive,
	wipLeads: () => wipCount > 0,
	request: requestRead,
});
const scroller = new GraphScroller({
	pages,
	rows: () => displayItems,
	list: () => listRef,
	viewport: listViewport,
	mountedRow: (index) =>
		containerRef?.querySelector(`[data-original-index="${index}"]`) ?? null,
});
const search = new GraphSearch({
	repository: () => repoPath,
	pages,
	tabActive: () => tabActive,
	graphCurrent: () =>
		cachedGraphRevision === undefined || cachedGraphRevision <= pages.revision,
	watchNavigation() {
		const isUnmoved = scroller.watch();
		const isParentCurrent = snapshotNavigationIntent?.();

		return () => isUnmoved() && (isParentCurrent?.() ?? true);
	},
	select(oid, isWanted) {
		(oncommitnavigate ?? oncommitselect)?.(oid);
		const isParentCurrent = snapshotNavigationIntent?.();

		void scroller.toCommit(
			oid,
			() => isWanted() && (isParentCurrent?.() ?? true),
		);
	},
});
let searchOpen = $state(false);

let stashOids = $state<ReadonlySet<string>>(new Set());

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
		const stashes = await safeInvoke("list_stashes", {
			path,
		});
		if (!mounted || path !== repoPath) return;
		stashOids = new Set(stashes.map((stash) => stash.oid));
	} catch {
		if (mounted && path === repoPath) stashOids = new Set();
	}
}

const stashMapRefresh = createCoalescedTask(scheduler, loadStashMap);

let form = $state.raw<FormRequest | null>(null);

const loadedHead = $derived(pages.commits.find((c) => c.is_head));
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
		commits: pages.commits,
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
			scroller.claim();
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
		checkOut: (ref) => checkOutRef(repoPath, ref),
		onScreen: () => mounted,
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

// Reports the rows and whether more follow, so the parent can work out where
// Next and Previous lead.
$effect(() => {
	oncommitschange?.(displayItems, pages.hasMore);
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

onDestroy(() => stashMapRefresh.dispose());

/** Shows a commit's row, loading history until it is there. */
export function scrollToOid(
	oid: string,
	isStillRequested?: () => boolean,
): Promise<void> {
	return scroller.toCommit(oid, isStillRequested);
}

/** How many rows are loaded, so a rebuild can answer with the same depth rather
 *  than replacing the list with page one. */
export function loadedRows(): number {
	return pages.commits.length;
}

/** Forgets the revision of the graph shown: the server that replaced the one that
 *  answered numbers its graphs from its own start. */
export function forgetRevision(): void {
	pages.forgetRevision();
}

/** Adopts the prefix returned by a visibility change. */
export function showGraph(response: GraphResponse): void {
	pages.show(response);
	stats.requestWorktree();
}

$effect(() => {
	if (!pages.ready || !tabActive || !refVisibilityResolved) return;
	if (cachedGraphRevision === undefined) return;

	const revision = cachedGraphRevision;
	untrack(() => {
		if (revision > pages.revision) pages.requestCatchUp();
	});
});

$effect(() => {
	if (wipRefreshSignal !== undefined && wipRefreshSignal > 0) {
		untrack(() => {
			stats.requestWorktree();
			requestRead(stashMapRefresh);
		});
	}
});

$effect(() => {
	if (!pagesReadable) return;

	untrack(async () => {
		await pages.loadNext();
		await stashMapRefresh.run();
	});
});

let readyReported = false;
$effect(() => {
	if (readyReported || pages.loading || pages.awaitingFirst) return;
	readyReported = true;
	untrack(() => {
		void tick().then(() => {
			if (mounted) onready?.();
		});
	});
});

// Clear the transient range base whenever the active review changes — the base
// names a commit in one review's set and means nothing in another's.
$effect(() => {
	void reviewComments?.activeReviewId;
	pendingBase = null;
});

// A refresh signalled before the stored ref visibility is known waits for it, since
// the graph it would read still shows the refs the user hid.
$effect(() => {
	if (!refVisibilityResolved || refreshSignal === undefined) return;

	const generation = refreshSignal;
	untrack(() => {
		if (generation > consumedRefreshSignal) pages.refresh();
	});
});

let searchBar = $state<SearchBar | null>(null);
export function openFind() {
	if (!tabActive) return;

	if (searchOpen) searchBar?.focusQuery();
	else searchOpen = true;
}

function handleSearchClose() {
	searchOpen = false;
	search.type("");
	containerRef?.focus();
}

function handleRowSelect(oid: string, mods?: SelectModifiers) {
	scroller.claim();
	if (oid === "__wip__") onWipClick?.();
	else oncommitselect?.(oid, mods);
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
		scroller.rowsPerPage(),
	);
	if (nextIdx === null) return;

	const commit = items[nextIdx];
	const isLatest = scroller.claim();
	if (commit.oid === "__wip__") {
		onWipClick?.();
	} else {
		(oncommitnavigate ?? oncommitselect)?.(commit.oid);
	}

	void scroller.reveal(nextIdx, isLatest);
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
				query={search.text}
				currentIndex={search.index}
				totalMatches={search.matchCount}
				searching={search.searching}
				onquerychange={(text) => search.type(text)}
				onnext={() => search.step(1)}
				onprev={() => search.step(-1)}
				onclose={handleSearchClose}
			/>
		{/if}

		{#if pages.commits.length === 0 && (pages.loading || pages.awaitingFirst)}
			<GraphSkeleton rows={SKELETON_COUNT} inset />
		{:else if pages.commits.length === 0 && pages.error}
			<!-- Initial load error -->
			<div class="error-banner m-4 rounded px-4 py-3 text-body">
				{pages.error}
			</div>
		{:else}
			{#snippet graphOverlay(height: number, firstRow: number, lastRow: number)}
				<GraphOverlay
					rows={displayItems}
					laneCount={pages.laneCount}
					{columns}
					{pans}
					rowHeight={scroller.rowHeight}
					{height}
					{firstRow}
					{lastRow}
					{hoveredRow}
					dimmed={search.matches.size > 0}
					pointer={refPointer}
				/>
			{/snippet}

			<VirtualList
				bind:this={listRef}
				items={displayItems}
				defaultEstimatedItemHeight={ROW_HEIGHT}
				bind:measuredItemHeight={scroller.rowHeight}
				onLoadMore={() => void pages.loadNext()}
				onrangechange={(start, end) => stats.render(start, end)}
				loadMoreThreshold={50}
				hasMore={pages.hasMore}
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
						isSearchMatch={search.matches.has(commit.oid)}
						isCurrentMatch={commit.oid === search.currentMatch}
						isSearchActive={search.matches.size > 0}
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
							? stats.worktree
							: stats.of(commit.oid)}
						messageScrollX={pans.messageOffset}
					/>
				{/snippet}
			</VirtualList>

			<!-- Mid-scroll skeleton (more commits loading) -->
			{#if pages.loading && pages.commits.length > 0}
				<GraphSkeleton rows={PAGE_SKELETON_COUNT} />
			{/if}

			<!-- Mid-scroll error + retry -->
			{#if pages.error && pages.commits.length > 0}
				<div class="flex items-center gap-3 px-4 py-2">
					<span class="error-text text-body">{pages.error}</span>
					<Button onclick={() => void pages.loadNext()}>Retry</Button>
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
