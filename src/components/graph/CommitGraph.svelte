<script lang="ts">
import { onDestroy, tick, untrack } from "svelte";
import { CoalescedTask } from "../../lib/coalesced-task.js";
import type { RebasePreviewTarget } from "../../lib/command-arguments.js";
import type { GraphCommit, GraphResponse } from "../../lib/command-replies.js";
import { ColumnPans } from "../../lib/graph/column-pans.svelte.js";
import { authorShowsName } from "../../lib/graph/column-widths.js";
import type {
	ComparedCommits,
	SelectModifiers,
} from "../../lib/graph/compare-select.js";
import { GraphColumns } from "../../lib/graph/graph-columns.svelte.js";
import { TABLE_INSET_X } from "../../lib/graph/graph-constants.js";
import { GraphDiffStats } from "../../lib/graph/graph-diff-stats.svelte.js";
import { graphKeyTarget, isGraphKey } from "../../lib/graph/graph-keys.js";
import { GraphMenus } from "../../lib/graph/graph-menus.svelte.js";
import { GraphPages } from "../../lib/graph/graph-pages.svelte.js";
import {
	type GraphList,
	type GraphPlace,
	GraphScroller,
} from "../../lib/graph/graph-scroller.svelte.js";
import { GraphSearch } from "../../lib/graph/graph-search.svelte.js";
import { isWipRow, WIP_OID, withWipRow } from "../../lib/graph/wip-row.js";
import { focusInEditable, keyChord } from "../../lib/keyboard.js";
import type { OpenMessageEditor } from "../../lib/message-editor.js";
import type { RefPointer } from "../../lib/refs/ref-menu.js";
import type { RemoteState } from "../../lib/remote/remote-state.svelte.js";
import type { TallyMap } from "../../lib/review/comment-tallies.js";
import type { ReviewComments } from "../../lib/review/review-comments.svelte.js";
import { getScheduler } from "../../lib/scheduler.js";
import { createHorizontalScrollSync } from "../../lib/scroll/scroll-sync.js";
import { measureTextWidth } from "../../lib/text-measure.js";
import type { WipStats } from "../../lib/types.js";
import Button from "../../lib/ui/Button.svelte";
import InputDialog from "../InputDialog.svelte";
import SearchBar from "../SearchBar.svelte";
import VirtualList from "../VirtualList.svelte";
import CommitRow from "./CommitRow.svelte";
import GraphHeader from "./GraphHeader.svelte";
import GraphOverlay from "./GraphOverlay.svelte";
import GraphSkeleton from "./GraphSkeleton.svelte";

interface Props {
	onready: () => void;
	repoPath: string;
	remoteState: RemoteState;
	headBranch?: string;
	oncommitselect: (oid: string, mods?: SelectModifiers) => void;
	oncomparecommits: (commits: ComparedCommits) => void;
	oncommitnavigate: (oid: string) => void;
	onsearchleave: () => void;
	snapshotNavigationIntent: () => () => boolean;
	oncommitschange: (
		displayItems: readonly GraphCommit[],
		hasMore: boolean,
	) => void;
	wipCount: number;
	wipMessage: string;
	wipStats: WipStats;
	onWipClick: () => void;
	onFocusDraftSummary: () => void;
	draftSummaryFocused: boolean;
	refreshSignal: number;
	consumedRefreshSignal: number;
	onrefreshconsumed: (generation: number) => void;
	wipRefreshSignal: number;
	cachedGraphRevision?: number;
	refreshImmediately: boolean;
	selectedCommitOid: string | null;
	/** The commit the user chose last, which runs ahead of `selectedCommitOid`
	 *  while its details are read. */
	navigationCommitOid: string | null;
	compareOids: ReadonlySet<string>;
	onopenrebaseeditor: (target: RebasePreviewTarget) => void;
	onopenmessageeditor: OpenMessageEditor;
	tabActive: boolean;
	commentTallies: TallyMap;
	reviewComments: Pick<ReviewComments, "oids" | "activeReviewId">;
	/** The first page waits for this, since open_repo builds its first graph
	 *  with nothing hidden. */
	visibilityResolved: boolean;
	/** The first page waits for this, so no change falls between that page's
	 *  read and the listener. */
	repoListenerSettled: boolean;
}

let {
	repoPath,
	remoteState,
	headBranch,
	onready,
	oncommitselect,
	oncomparecommits,
	oncommitnavigate,
	onsearchleave,
	snapshotNavigationIntent,
	oncommitschange,
	wipCount,
	wipMessage,
	wipStats,
	onWipClick,
	onFocusDraftSummary,
	draftSummaryFocused,
	refreshSignal,
	consumedRefreshSignal,
	onrefreshconsumed,
	wipRefreshSignal,
	cachedGraphRevision,
	refreshImmediately,
	selectedCommitOid,
	navigationCommitOid,
	compareOids,
	onopenrebaseeditor,
	onopenmessageeditor,
	tabActive,
	commentTallies,
	reviewComments,
	visibilityResolved: refVisibilityResolved,
	repoListenerSettled,
}: Props = $props();
// Derived, so an update from the parent that changes neither flag starts no page.
const pagesReadable = $derived(refVisibilityResolved && repoListenerSettled);
const scheduler = getScheduler();
const uncommittedChangesShown = $derived(
	!navigationCommitOid && compareOids.size === 0,
);

const SKELETON_COUNT = 10;
const PAGE_SKELETON_COUNT = 3;

let containerRef = $state<HTMLDivElement | null>(null);
let header = $state<GraphHeader | null>(null);
let listRef = $state<GraphList | null>(null);

function listViewport(): HTMLElement | null {
	return (
		containerRef?.querySelector<HTMLElement>(".virtual-list-viewport") ?? null
	);
}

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
	notification: () => refreshSignal,
	notificationAnswered: (generation) => onrefreshconsumed(generation),
	readWorktree: (): Promise<unknown> =>
		Promise.all([stats.readWorktree(), menus.stashes.run()]),
	appended: (commits) => columns.measure(commits),
	replaced(commits) {
		columns.remeasure(commits);
		stats.keepOnly(commits);
	},
	confirmed: () => stats.askAgain(),
	holdPlace: () => scroller.holdPlace(),
});
const worktreeDirty = $derived(wipCount > 0);
const displayItems = $derived(
	worktreeDirty ? withWipRow(pages.commits) : pages.commits,
);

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
		void wipMessage;
		void columns.widths;
		void rowWidth;
	},
});

const stats = new GraphDiffStats({
	repository: () => repoPath,
	pages,
	columns,
	tabActive: () => tabActive,
	wipLeads: () => worktreeDirty,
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
const search = new GraphSearch(scheduler, {
	repository: () => repoPath,
	pages,
	tabActive: () => tabActive,
	graphCurrent: () =>
		cachedGraphRevision === undefined || cachedGraphRevision <= pages.revision,
	watchNavigation() {
		const isUnmoved = scroller.watch();
		const isParentCurrent = snapshotNavigationIntent();

		return () => isUnmoved() && isParentCurrent();
	},
	select(oid, isWanted) {
		if (!searchLed) onsearchleave();
		searchLed = true;
		oncommitnavigate(oid);
		const isParentCurrent = snapshotNavigationIntent();

		void scroller.toCommit(oid, () => isWanted() && isParentCurrent());
	},
});
let searchOpen = $state(false);
let searchLed = false;

const reviewOids = $derived(reviewComments.oids);

const menus = new GraphMenus(scheduler, {
	repository: () => repoPath,
	remoteState: () => remoteState,
	commits: () => pages.commits,
	headBranch: () => headBranch,
	selected: () => selectedCommitOid,
	inReview: (oid) => reviewOids.has(oid),
	activeReview: () => reviewComments.activeReviewId,
	compare(commits) {
		scroller.claim();
		oncomparecommits(commits);
	},
	messageEditor: () => onopenmessageeditor,
	rebaseEditor: () => onopenrebaseeditor,
});
const refPointer: RefPointer = {
	openMenu: menus.ofRef,
	checkOut: menus.checkOut,
	onfocus: keepFocusOnList,
};

$effect(() => {
	oncommitschange(displayItems, pages.hasMore);
});

let hoveredRow = $state<number | null>(null);

// A row unmounts once it scrolls out of the rendered window, taking focus and the arrow
// keys with it.
function keepFocusOnList() {
	containerRef?.focus();
}

export function scrollToOid(
	oid: string,
	isStillRequested?: () => boolean,
): Promise<void> {
	return scroller.toCommit(oid, isStillRequested);
}

export function place(): GraphPlace | null {
	return scroller.place();
}

export function showPlace(left: GraphPlace): void {
	scroller.showPlace(left);
}

export function loadedRows(): number {
	return pages.commits.length;
}

/** The server that replaced the one that answered numbers its graphs from
 *  its own start. */
export function forgetRevision(): void {
	pages.forgetRevision();
}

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
	if (wipRefreshSignal > 0) {
		untrack(() => {
			stats.requestWorktree();
			requestRead(menus.stashes);
		});
	}
});

$effect(() => {
	if (!pagesReadable) return;

	untrack(async () => {
		await pages.loadNext();
		await menus.stashes.run();
	});
});

let readyReported = false;
$effect(() => {
	if (readyReported || pages.loading || pages.awaitingFirst) return;
	readyReported = true;
	untrack(() => {
		void tick().then(() => {
			if (mounted) onready();
		});
	});
});

// The graph read before then still shows the refs the user hid.
$effect(() => {
	if (!refVisibilityResolved) return;

	const generation = refreshSignal;
	untrack(() => {
		if (generation > consumedRefreshSignal) pages.refresh();
	});
});

let searchBar = $state<SearchBar | null>(null);
export function openFind() {
	if (!tabActive) return;

	if (searchOpen) {
		searchBar?.focusQuery();
		return;
	}

	searchLed = false;
	searchOpen = true;
}

function handleSearchClose() {
	searchOpen = false;
	search.type("");
	containerRef?.focus();
}

function handleRowSelect(oid: string, mods?: SelectModifiers) {
	scroller.claim();
	if (oid === WIP_OID) onWipClick();
	else oncommitselect(oid, mods);
}

function handleKeydown(e: KeyboardEvent) {
	const chord = keyChord(e);
	if (!isGraphKey(chord)) return;
	if (focusInEditable(document.activeElement)) return;

	e.preventDefault();

	const items = displayItems;
	if (items.length === 0) return;

	const wipLeads = isWipRow(items[0]);
	const currentIdx =
		!navigationCommitOid && wipLeads
			? 0
			: items.findIndex((c) => c.oid === navigationCommitOid);

	const nextIdx = graphKeyTarget(chord, {
		current: currentIdx,
		count: items.length,
		pageRows: scroller.rowsPerPage(),
	});
	if (nextIdx === null) return;

	const commit = items[nextIdx];
	const isLatest = scroller.claim();
	if (isWipRow(commit)) {
		onWipClick();
	} else {
		oncommitnavigate(commit.oid);
	}

	void scroller.reveal(nextIdx, isLatest);
}

// A list another pane covers takes no focus, which that pane's keys would otherwise
// lose.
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
				bind:rowHeight={scroller.rowHeight}
				onLoadMore={() => pages.loadNext()}
				onrangechange={(start, end) => stats.render(start, end)}
				hasMore={pages.hasMore}
				overlay={graphOverlay}
				minContentWidth={columns.tableMinWidth + 2 * TABLE_INSET_X}
			>
				{#snippet renderItem(commit, index)}
					<CommitRow
						{commit}
						onselect={handleRowSelect}
						oncontextmenu={menus.ofCommit}
						onenter={() => (hoveredRow = index)}
						onleave={() => (hoveredRow = null)}
						onfocus={keepFocusOnList}
						columnVisibility={columns.visible}
						selected={isWipRow(commit)
							? uncommittedChangesShown
							: commit.oid === navigationCommitOid ||
								compareOids.has(commit.oid)}
						isSearchMatch={search.matches.has(commit.oid)}
						isCurrentMatch={commit.oid === search.currentMatch}
						isSearchActive={search.matches.size > 0}
						inSession={reviewOids.has(commit.oid)}
						isPendingBase={menus.rangeBase === commit.oid}
						commentTally={commentTallies.get(commit.oid) ?? null}
						wipMessage={isWipRow(commit) ? wipMessage : undefined}
						wipStats={isWipRow(commit) ? wipStats : undefined}
						onfocusdraftsummary={isWipRow(commit)
							? onFocusDraftSummary
							: undefined}
						draftSummaryFocused={isWipRow(commit) && draftSummaryFocused}
						diffStat={isWipRow(commit) ? stats.worktree : stats.of(commit.oid)}
						messageScrollX={pans.messageOffset}
					/>
				{/snippet}
			</VirtualList>

			{#if pages.loading && pages.commits.length > 0}
				<GraphSkeleton rows={PAGE_SKELETON_COUNT} />
			{/if}

			{#if pages.error && pages.commits.length > 0}
				<div class="flex items-center gap-3 px-4 py-2">
					<span class="error-text text-body">{pages.error}</span>
					<Button onclick={() => void pages.loadNext()}>Retry</Button>
				</div>
			{/if}
		{/if}
	</div>
</div>

{#if menus.form}
	{@const { title, confirmLabel, fields } = menus.form}
	<InputDialog
		{title}
		{confirmLabel}
		{fields}
		onsubmit={(values) => menus.submitForm(values)}
		oncancel={menus.closeForm}
	/>
{/if}

<style>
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
