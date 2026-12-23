<script lang="ts">
import { writeText } from "@tauri-apps/plugin-clipboard-manager";
import { BAR_HEIGHT } from "../../lib/chrome-heights.js";
import type { Thread } from "../../lib/command-replies.js";
import { errorMessage } from "../../lib/error-report.js";
import { filterShortcut } from "../../lib/filter-shortcut.js";
import { failedForNoConnection } from "../../lib/machines/machine-connections.svelte.js";
import { plural } from "../../lib/plural.js";
import { CommitNote } from "../../lib/repo/commit-note.svelte.js";
import {
	deleteThread,
	editThread,
	setThreadState,
} from "../../lib/review/review-comment-actions.js";
import type { ReviewComments } from "../../lib/review/review-comments.svelte.js";
import { ReviewCursor } from "../../lib/review/review-cursor.svelte.js";
import type {
	ReviewNoteEditorSession,
	ThreadEditorSession,
} from "../../lib/review/review-editors.svelte.js";
import { ReviewFocus } from "../../lib/review/review-focus.svelte.js";
import {
	onReviewKeys,
	REVIEW_KEY_LEGEND,
} from "../../lib/review/review-keys.js";
import type {
	ReviewFile,
	ReviewGroup,
} from "../../lib/review/review-sections.js";
import type { ReviewSessionManager } from "../../lib/review/review-session.svelte.js";
import {
	provideReviewVisibility,
	ReviewVisibility,
} from "../../lib/review/review-visibility.svelte.js";
import { ShownThreads } from "../../lib/review/shown-threads.svelte.js";
import { ThreadResolutions } from "../../lib/review/thread-resolutions.svelte.js";
import { UnreadReplies } from "../../lib/review/unread-replies.svelte.js";
import { RememberedScroll } from "../../lib/scroll/remembered-scroll.svelte.js";
import { showToast } from "../../lib/toast.svelte.js";
import type { ThreadFilter } from "../../lib/types.js";
import Keycap from "../../lib/ui/Keycap.svelte";
import LinkButton from "../../lib/ui/LinkButton.svelte";
import ReviewBranchSection from "./ReviewBranchSection.svelte";
import ReviewCommitGroup from "./ReviewCommitGroup.svelte";
import ReviewHeader from "./ReviewHeader.svelte";
import ReviewPlaceholder from "./ReviewPlaceholder.svelte";
import ThreadCard from "./ThreadCard.svelte";

interface Props {
	repoPath: string;
	session: ReviewSessionManager;
	/** The reviews and their threads, which outlive the panel. */
	reviewComments: ReviewComments;
	onJump: (thread: Thread) => void;
	/** Shows a commit in the graph, which leaves the review. */
	onJumpToCommit: (commitOid: string) => void;
	/** Opens the file finder. */
	oncommentonfile: () => void;
	/** Opens a file's current content, where the threads on it live. */
	onopenfile: (filePath: string) => void;
	/** The branch checked out, or null while HEAD is detached. Uncommitted work
	 *  and threads on current files belong to it. */
	headBranch?: string | null;
	/** Which threads the app shows, shared with the diff and the graph. */
	threadFilter: ThreadFilter;
	onthreadfilterchange: (filter: ThreadFilter) => void;
	editorSessionForThread?: (thread: Thread) => ThreadEditorSession;
	editorNoteSessionFor: (
		reviewId: string | null,
		surface: string,
	) => ReviewNoteEditorSession;
	/** Whether this panel answers the keys. Every tab keeps its own mounted. */
	keysActive: boolean;
	/** Whether this is the tab in front, where a diff can cover the panel. */
	tabActive?: boolean;
	/** False while a diff that a jump opened covers the panel. */
	shown: boolean;
	/** The list of reviews beside the panel, which leaves the keys to it. */
	reviewList?: HTMLElement | null;
	/** Whether the app's window has the focus. A reply on screen in a window the
	 *  user is not looking at stays unread. */
	windowFocused: boolean;
}

let {
	repoPath,
	session,
	reviewComments,
	onJump,
	onJumpToCommit,
	oncommentonfile,
	onopenfile,
	headBranch = null,
	threadFilter,
	onthreadfilterchange,
	editorSessionForThread,
	editorNoteSessionFor,
	keysActive,
	tabActive = true,
	shown,
	reviewList = null,
	windowFocused,
}: Props = $props();

let panel = $state<HTMLElement>();
let body = $state<HTMLElement>();
let header = $state<ReviewHeader>();
const cards = new Map<string, ReturnType<typeof ThreadCard>>();

const visible = $derived(keysActive && shown);
const reviewId = $derived(reviewComments.shownReviewId);
const review = $derived(reviewComments.shownReview);
const all = $derived(reviewComments.shownThreads);

const threads = new ShownThreads({
	reviewId: () => reviewId,
	threads: () => all,
	commits: () => reviewComments.shownCommits,
	headBranch: () => headBranch,
	filter: () => threadFilter,
	onfilter: (filter) => onthreadfilterchange(filter),
});
const cursor = new ReviewCursor({
	reviewId: () => reviewId,
	threads: () => threads.inOrder,
	body: () => body,
	visible: () => visible,
});
const scrollTops = new Map<string, number>();
const scroll = new RememberedScroll({
	shown: () => reviewId,
	ready: () => shown && reviewComments.shownReadState === "ready",
	scroller: () => body,
	tops: () => scrollTops,
});
const note = new CommitNote({
	repoPath: () => repoPath,
	session: () =>
		editorNoteSessionFor(reviewComments.activeReviewId, "review-note"),
	activeReview: () => reviewComments.activeReview,
});

const visibility = new ReviewVisibility();
provideReviewVisibility(visibility);
$effect(() => {
	if (body) return visibility.connect(body, stickyBarsAbove);
});
const unread = new UnreadReplies({
	repoPath: () => repoPath,
	threads: () => all,
	shown: () => threads.inOrder,
	visibility,
	watched: () => visible && windowFocused,
});
const focus = new ReviewFocus({
	cursor,
	panel: () => panel,
	visible: () => visible,
	shown: () => shown,
	tabActive: () => tabActive,
});

refreshOnEntry();
const resolutions = new ThreadResolutions({
	comments: () => reviewComments,
	repoPath: () => repoPath,
	visible: () => visible,
	onfailure: reportReadFailure,
});
announceReadFailures();

onReviewKeys({
	cursor,
	active: () => visible,
	owns: (element) =>
		panel?.contains(element) === true || reviewList?.contains(element) === true,
	open: (thread) => {
		if (resolutions.isJumpable(thread)) jump(thread);
	},
	reply: (thread) => cards.get(thread.id)?.focusReply(),
	setState: (thread, state) => void setThreadState(repoPath, thread.id, state),
});

/** The branch and commit bars stick over every card, and a file's bar only
 *  inside its own block, so a note on a whole commit sits under two bars. */
function stickyBarsAbove(element: Element): number {
	return element.closest("[data-review-file]")
		? 3 * BAR_HEIGHT
		: 2 * BAR_HEIGHT;
}

/** Reads the commits again the first time the panel shows, since the graph the
 *  reader comes from may have moved on. */
function refreshOnEntry() {
	let refreshed = false;
	$effect(() => {
		if (!visible || refreshed) return;

		refreshed = true;
		void reviewComments.refresh();
	});
}

/** Says once that the reviews cannot be read, and again if that comes back
 *  after a clean read. A refused store fails every read, and the poll reads on
 *  every change. */
function announceReadFailures() {
	let announced: string | null = null;
	$effect(() => {
		if (!tabActive) return;

		const failure = reviewComments.lastError;
		if (failure === announced) return;

		announced = failure;
		if (failure !== null) reportReadFailure(failure);
	});
}

function reportReadFailure(reason: unknown) {
	if (failedForNoConnection(reason)) return;

	const detail = errorMessage(reason, "unknown error");
	showToast(`Failed to load review comments: ${detail}.`, "error");
}

/** Goes to a thread's code, which is the thread to come back to. */
function jump(thread: Thread) {
	cursor.place(thread);
	focus.leaveForCode();
	onJump(thread);
}

function openFile(group: ReviewGroup, file: ReviewFile) {
	if (group.kind === "current") {
		onopenfile(file.path);
		return;
	}

	const first = file.threads.find((thread) => threads.shows(thread));
	if (first) jump(first);
}

/** Copies the threads the panel shows, so the filter decides what the agent
 *  reads. */
async function copyThreads() {
	if (!reviewId) return;

	const copied = reviewId;
	const ids = threads.toCopy.map(({ id }) => id);
	try {
		await writeText(await session.generate(repoPath, copied, ids));
		showToast(
			`Copied ${plural(ids.length, "thread")} from ${copied} as an agent prompt`,
			"success",
		);
	} catch (e) {
		showToast(`Failed to copy: ${errorMessage(e, "unknown error")}`, "error");
	}
}
</script>

{#snippet card(thread: Thread)}
	<ThreadCard
		searchQuery={threads.shows(thread) ? threads.query : ""}
		{thread}
		{repoPath}
		onedit={(id, text) => editThread(repoPath, id, text)}
		ondelete={(id) => deleteThread(repoPath, id)}
		confirmDelete={true}
		variant="panel"
		bind:this={
			() => cards.get(thread.id),
			(mounted) => {
	if (mounted) cards.set(thread.id, mounted);
	else cards.delete(thread.id);
}
		}
		scoped
		focused={cursor.isOn(thread)}
		cursorShown={cursor.drawn}
		onfocusrequest={() => cursor.press(thread)}
		onjump={jump}
		jumpable={resolutions.isJumpable(thread)}
		orphaned={resolutions.isOrphan(thread)}
		orphanLabel={resolutions.orphanLabel(thread)}
		{editorSessionForThread}
		unread={unread.marks(thread)}
	/>
{/snippet}

{#snippet group(group: ReviewGroup)}
	<ReviewCommitGroup
		{group}
		{threads}
		{note}
		{reviewComments}
		{card}
		onopencommit={onJumpToCommit}
		onopenfile={openFile}
	/>
{/snippet}

{#snippet showMore()}
	<LinkButton tone="accent" onclick={() => threads.showMore()}
		>{threads.searching ? "Clear text filter" : "Show all"}</LinkButton
	>
{/snippet}

<section
	aria-label="Review threads"
	class="flex flex-col flex-1 min-h-0 overflow-hidden bg-surface outline-none"
	tabindex="-1"
	bind:this={panel}
	use:filterShortcut={() => header?.focusFilter()}
	onfocusin={focus.remember}
	onfocusout={focus.forget}
>
	<ReviewHeader
		{repoPath}
		{review}
		active={reviewId === reviewComments.activeReviewId}
		{threads}
		hasThreads={all.length > 0}
		unreadCount={unread.count}
		oncopy={copyThreads}
		{oncommentonfile}
		bind:this={header}
	/>
	<div
		bind:this={body}
		onscroll={scroll.onscroll}
		class="review-body flex flex-col flex-1 min-h-0 overflow-auto pb-6 bg-bg text-text text-callout leading-normal"
	>
		{#if all.length === 0}
			<ReviewPlaceholder {repoPath} {reviewComments} />
		{:else if threads.matching.length === 0}
			<p class="m-0 px-4 py-6 text-text-muted">
				{threads.searching
					? "No threads match this filter."
					: "No threads here."}
				{@render showMore()}
			</p>
		{/if}

		{#each threads.sections as section (section.key)}
			<ReviewBranchSection {section} {threads} {group} />
		{/each}

		{#if threads.matching.length > 0 && threads.hiddenCount > 0}
			<p class="m-0 px-4 pt-3 text-small text-text-muted">
				{plural(threads.hiddenCount, "thread")}
				hidden.
				{@render showMore()}
			</p>
		{/if}
	</div>
	{#if threads.inOrder.length > 0}
		<p
			role="note"
			aria-label="Keyboard shortcuts"
			class="keys flex items-center gap-1 h-bar px-4 m-0 shrink-0 overflow-hidden whitespace-nowrap text-small text-text-subtle"
		>
			{#each REVIEW_KEY_LEGEND as { keys, meaning } (meaning)}
				{#each keys as key (key)}
					<Keycap>{key}</Keycap>
				{/each}
				<span class="mr-2">{meaning}</span>
			{/each}
		</p>
	{/if}
</section>

<style>
.keys {
	border-top: 1px solid var(--color-border);
}
/* A card the keys move to stops below the branch, commit and file bars, not
   under them. */
.review-body {
	scroll-padding-top: calc(3 * var(--bar-h));
}
</style>
