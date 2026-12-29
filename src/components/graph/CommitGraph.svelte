<script lang="ts">
import { onDestroy, tick, untrack } from "svelte";
import type { RebasePreviewTarget } from "../../lib/command-arguments.js";
import { inOneMessage } from "../../lib/error-report.js";
import { authorShowsName } from "../../lib/graph/column-content.js";
import { ColumnPans } from "../../lib/graph/column-pans.svelte.js";
import type { ColumnVisibility } from "../../lib/graph/column-visibility.js";
import type { RowClick } from "../../lib/graph/compare-select.js";
import { GraphColumns } from "../../lib/graph/graph-columns.svelte.js";
import { TABLE_INSET_X } from "../../lib/graph/graph-constants.js";
import { GraphDiffStats } from "../../lib/graph/graph-diff-stats.svelte.js";
import { graphKeyTarget, isGraphKey } from "../../lib/graph/graph-keys.js";
import { GraphMenus } from "../../lib/graph/graph-menus.svelte.js";
import type { GraphPages } from "../../lib/graph/graph-pages.svelte.js";
import {
	type GraphList,
	type GraphPlace,
	GraphScroller,
} from "../../lib/graph/graph-scroller.svelte.js";
import { GraphSearch } from "../../lib/graph/graph-search.svelte.js";
import type { GraphSelection } from "../../lib/graph/graph-selection.js";
import {
	type GraphRow,
	indexOfCommit,
	WipRow,
} from "../../lib/graph/wip-row.js";
import type { WipRowView } from "../../lib/graph/wip-row-view.js";
import { itemAt, lastItem } from "../../lib/item-at.js";
import { focusInEditable, keyChord } from "../../lib/keyboard.js";
import type { OpenMessageEditor } from "../../lib/message-editor.js";
import type { RefPointer } from "../../lib/refs/ref-menu.js";
import type { RemoteState } from "../../lib/remote/remote-state.svelte.js";
import type { RepositoryChanges } from "../../lib/repository-changes.js";
import type { CommentTallies } from "../../lib/review/comment-tallies.js";
import type { ReviewComments } from "../../lib/review/review-comments.svelte.js";
import { getScheduler } from "../../lib/scheduler.js";
import { createHorizontalScrollSync } from "../../lib/scroll/scroll-sync.js";
import type { LoadedPreference } from "../../lib/settings/loaded-preference.svelte.js";
import { measureTextWidth } from "../../lib/text-measure.js";
import Button from "../../lib/ui/Button.svelte";
import PaneMessage from "../../lib/ui/PaneMessage.svelte";
import StatusLine from "../../lib/ui/StatusLine.svelte";
import InputDialog from "../InputDialog.svelte";
import SearchBar from "../SearchBar.svelte";
import CommitRow from "./CommitRow.svelte";
import GraphHeader from "./GraphHeader.svelte";
import GraphOverlay from "./GraphOverlay.svelte";
import GraphSkeleton from "./GraphSkeleton.svelte";
import UncommittedRow from "./UncommittedRow.svelte";
import VirtualList from "./VirtualList.svelte";

interface Props {
	onready: () => void;
	repoPath: string;
	pages: GraphPages;
	remoteState: RemoteState;
	headBranch: string | null;
	selection: GraphSelection;
	onsearchleave: () => void;
	wip: WipRowView;
	changes: RepositoryChanges;
	onopenrebaseeditor: (target: RebasePreviewTarget) => void;
	onopenmessageeditor: OpenMessageEditor;
	tabActive: boolean;
	columnVisibility: LoadedPreference<ColumnVisibility>;
	commentTallies: Pick<CommentTallies, "byCommit" | "uncommitted">;
	reviewComments: Pick<ReviewComments, "oids" | "activeReviewId">;
}

const {
	repoPath,
	pages,
	remoteState,
	headBranch,
	onready,
	selection,
	onsearchleave,
	wip,
	changes,
	onopenrebaseeditor,
	onopenmessageeditor,
	tabActive,
	columnVisibility,
	commentTallies,
	reviewComments,
}: Props = $props();
const scheduler = getScheduler();
const uncommittedChangesShown = $derived(
	selection.requestedOid === null && selection.compared.size === 0,
);

const SKELETON_COUNT = 10;
const PAGE_SKELETON_COUNT = 3;

let containerRef = $state<HTMLDivElement | null>(null);
let header = $state<GraphHeader | null>(null);
let listRef = $state<GraphList | null>(null);

const syncTableScroll = createHorizontalScrollSync();

$effect(() => {
	const viewport = listRef?.scroller();
	if (!viewport) return;

	return syncTableScroll(viewport);
});

let mounted = true;
onDestroy(() => {
	mounted = false;
});

let rowWidth = $state(0);

$effect(() => {
	const list = containerRef;
	if (!list) return;

	const observer = new ResizeObserver((entries) => {
		rowWidth = lastItem(entries).contentRect.width - 2 * TABLE_INSET_X;
	});
	observer.observe(list);

	return () => observer.disconnect();
});

const columns = new GraphColumns({
	repository: () => repoPath,
	commits: () => pages.commits,
	laneCount: () => pages.laneCount,
	rowWidth: () => rowWidth,
	visibility: untrack(() => columnVisibility),
});
const pans = new ColumnPans({
	columns,
	laneCount: () => pages.laneCount,
	viewport: () => listRef?.scroller() ?? null,
	messageWidth: () => header?.messageWidth() ?? 0,
	trackRows() {
		void pages.rows;
		void columns.widths;
		void rowWidth;
	},
});

const stats = new GraphDiffStats({
	repository: () => repoPath,
	pages: untrack(() => pages),
	columns,
	tabActive: () => tabActive,
});
const scroller = new GraphScroller({
	pages: untrack(() => pages),
	list: () => listRef,
	mountedRow: (index) =>
		containerRef?.querySelector(`[data-original-index="${index}"]`) ?? null,
});
const search = new GraphSearch(scheduler, {
	repository: () => repoPath,
	pages: untrack(() => pages),
	tabActive: () => tabActive,
	watchNavigation() {
		const isUnmoved = scroller.watch();
		const isParentCurrent = selection.watchForRequests();

		return () => isUnmoved() && isParentCurrent();
	},
	select(oid, isWanted) {
		if (!searchLed) onsearchleave();
		searchLed = true;
		selection.select(oid);
		const isParentCurrent = selection.watchForRequests();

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
	selected: () => selection.shownOid,
	inReview: (oid) => reviewOids.has(oid),
	activeReviewId: () => reviewComments.activeReviewId,
	compare(commits) {
		scroller.claim();
		selection.compareCommits(commits);
	},
	messageEditor: () => onopenmessageeditor,
	rebaseEditor: () => onopenrebaseeditor,
});
const refPointer: RefPointer = {
	openMenu: menus.ofRef,
	checkOut: menus.checkOut,
	onfocus: keepFocusOnList,
};

let hoveredRow = $state<number | null>(null);

// A row unmounts once it scrolls out of the rendered window, taking focus and the arrow
// keys with it.
function keepFocusOnList() {
	containerRef?.focus({ preventScroll: true });
}

export function scrollToOid(
	oid: string,
	isStillRequested: () => boolean,
): Promise<void> {
	return scroller.toCommit(oid, isStillRequested);
}

export function place(): GraphPlace | null {
	return scroller.place();
}

export function showPlace(left: GraphPlace): void {
	scroller.showPlace(left);
}

untrack(() => {
	pages.drawIn({
		appended: (commits) => columns.measure(commits),
		replaced(commits) {
			columns.remeasure(commits);
			stats.keepOnly(commits);
		},
		confirmed: () => stats.askAgain(),
		holdPlace: () => scroller.holdPlace(),
	});
	changes.follow("worktree", (start) => {
		start(stats.worktreeRead);
		start(menus.stashes);
	});
});

$effect(() => {
	if (pages.ready) untrack(() => void menus.stashes.run());
});

let readyReported = false;
$effect(() => {
	if (readyReported || !columns.settled) return;

	if (pages.loading || pages.awaitingFirst) return;

	readyReported = true;
	untrack(() => {
		void tick().then(() => {
			if (mounted) onready();
		});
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
	search.lookFor("");
	containerRef?.focus({ preventScroll: true });
}

function handleRowSelect(oid: string, click: RowClick) {
	scroller.claim();
	selection.click(oid, click);
}

function handleUncommittedSelect() {
	scroller.claim();
	wip.show();
}

function handleKeydown(event: KeyboardEvent) {
	const chord = keyChord(event);
	if (!isGraphKey(chord)) return;

	if (focusInEditable(document.activeElement)) return;

	event.preventDefault();

	const rows = pages.rows;
	if (rows.length === 0) return;

	const currentIndex =
		selection.requestedOid === null && pages.wipLeads
			? 0
			: indexOfCommit(rows, ({ oid }) => oid === selection.requestedOid);

	const nextIndex = graphKeyTarget(chord, {
		current: currentIndex,
		count: rows.length,
		pageRows: scroller.rowsPerPage(),
	});
	if (nextIndex === null) return;

	const row = itemAt(rows, nextIndex);
	const isLatest = scroller.claim();
	if (row instanceof WipRow) wip.show();
	else selection.select(row.oid);

	void scroller.reveal(nextIndex, isLatest);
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
				containerRef?.focus({ preventScroll: true });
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
	aria-label="Commits"
	aria-multiselectable="true"
	bind:this={containerRef}
	onkeydown={handleKeydown}
	oncontextmenu={(event) => void header?.openMenu(event)}
>
	<GraphHeader
		bind:this={header}
		{columns}
		syncScroll={syncTableScroll}
		onrefit={(column) => {
			if (column === "graph") pans.showGraphStart();
		}}
	/>

	{#snippet failure()}
		{pages.failure && inOneMessage(pages.failure)}
	{/snippet}
	{#snippet retry()}
		<Button onclick={() => void pages.loadNext()}>Retry</Button>
	{/snippet}

	<div
		class="flex-1 overflow-hidden relative"
		onwheel={(event) => pans.pan(event)}
	>
		{#if searchOpen}
			<SearchBar
				bind:this={searchBar}
				finder={search}
				placeholder="Search commits…"
				placement="floating"
				onclose={handleSearchClose}
			/>
		{/if}

		{#if !columns.settled ||
			(pages.commits.length === 0 && (pages.loading || pages.awaitingFirst))}
			<div data-testid="graph-loading" class="animate-appear-late">
				<GraphSkeleton rows={SKELETON_COUNT} inset />
			</div>
		{:else if pages.commits.length === 0 && pages.failure}
			<PaneMessage tone="fault" cause={pages.failure.cause} actions={retry}
				>{pages.failure.sentence}</PaneMessage
			>
		{:else if pages.rows.length === 0}
			<PaneMessage>No commits yet</PaneMessage>
		{:else}
			{#snippet graphOverlay(height: number, firstRow: number, lastRow: number)}
				<GraphOverlay
					rows={pages.rows}
					{columns}
					{pans}
					rowHeight={scroller.rowHeight}
					{height}
					{firstRow}
					{lastRow}
					{hoveredRow}
					dimmed={search.found}
					pointer={refPointer}
				/>
			{/snippet}

			<VirtualList
				bind:this={listRef}
				items={pages.rows}
				bind:rowHeight={scroller.rowHeight}
				onloadmore={() => pages.loadNext()}
				onrangechange={(start, end) => stats.render(start, end)}
				hasMore={pages.hasMore}
				overlay={graphOverlay}
				minContentWidth={columns.tableMinWidth + 2 * TABLE_INSET_X}
			>
				{#snippet renderItem(row: GraphRow, index: number)}
					{#if row instanceof WipRow}
						<UncommittedRow
							selected={uncommittedChangesShown}
							passedBySearch={search.found}
							columnVisibility={columns.visible}
							diffStat={stats.worktree}
							commentTally={commentTallies.uncommitted}
							{wip}
							onselect={handleUncommittedSelect}
							onenter={() => (hoveredRow = index)}
							onleave={() => (hoveredRow = null)}
							onfocus={keepFocusOnList}
						/>
					{:else}
						<CommitRow
							commit={row}
							onselect={handleRowSelect}
							oncontextmenu={menus.ofCommit}
							onenter={() => (hoveredRow = index)}
							onleave={() => (hoveredRow = null)}
							onfocus={keepFocusOnList}
							columnVisibility={columns.visible}
							selected={row.oid === selection.requestedOid ||
								selection.compared.has(row.oid)}
							standing={search.standingOf(row.oid)}
							inReview={reviewOids.has(row.oid)}
							isPendingBase={menus.rangeBase === row.oid}
							commentTally={commentTallies.byCommit.get(row.oid) ?? null}
							diffStat={stats.of(row.oid)}
							messageScrollX={pans.messageOffset}
						/>
					{/if}
				{/snippet}
			</VirtualList>

			{#if pages.loading && pages.commits.length > 0}
				<GraphSkeleton rows={PAGE_SKELETON_COUNT} />
			{/if}

			<div class={pages.failure && "px-4 py-2"}>
				<StatusLine
					tone={pages.failure ? "fault" : undefined}
					children={pages.failure ? failure : undefined}
					action={pages.failure ? retry : undefined}
				/>
			</div>
		{/if}
	</div>
</div>

{#if menus.form}
	{@const { title, commit, confirmLabel, fields, onsubmit } = menus.form}
	<InputDialog
		{title}
		{commit}
		{confirmLabel}
		{fields}
		{onsubmit}
		onclose={menus.closeForm}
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
</style>
