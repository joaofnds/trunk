<script lang="ts">
// The orphan badge, the file-ref jump affordance, and the diff excerpt are
// panel-context decorations. An inline card sits under the code it is on, so
// it names its lines and its review in place of the file and the excerpt.

import { flushSync } from "svelte";
import type { Thread } from "../../lib/command-replies.js";
import { ask } from "../../lib/dialog.js";
import {
	deleteReply,
	editReply,
} from "../../lib/review/review-comment-actions.js";
import { ThreadEditorSession } from "../../lib/review/review-editors.svelte.js";
import { isSettled } from "../../lib/review/review-filter.js";
import type { KeysActOn } from "../../lib/review/review-shortcuts.js";
import { reviewVisibility } from "../../lib/review/review-visibility.svelte.js";
import { ThreadFolds } from "../../lib/review/thread-folds.svelte.js";
import { diffLabel } from "../../lib/review/thread-labels.js";
import { threadLocation } from "../../lib/review/thread-location.js";
import FoldBar from "./FoldBar.svelte";
import StatePill from "./StatePill.svelte";
import ThreadActions from "./ThreadActions.svelte";
import ThreadDeleteBar from "./ThreadDeleteBar.svelte";
import ThreadExcerpt from "./ThreadExcerpt.svelte";
import ThreadFileRef from "./ThreadFileRef.svelte";
import ThreadLatest from "./ThreadLatest.svelte";
import ThreadLines from "./ThreadLines.svelte";
import ThreadReplies from "./ThreadReplies.svelte";
import ThreadReplyComposer from "./ThreadReplyComposer.svelte";
import ThreadRoot from "./ThreadRoot.svelte";
import ThreadScope from "./ThreadScope.svelte";
import UnreadMark from "./UnreadMark.svelte";

interface Props {
	thread: Thread;
	repoPath: string;
	onedit: (id: string, text: string) => Promise<boolean>;
	ondelete: (id: string) => void;
	// When true (default) confirm before deleting (mirrors the panel); when false
	// delete immediately (inline hosts).
	confirmDelete?: boolean;
	// "panel" (default) for the center-pane review panel; "inline" for diff /
	// commit-detail hosts, the compact card with no excerpt.
	variant?: "panel" | "inline";
	virtualized?: boolean;
	rangeAttached?: boolean;
	split?: boolean;
	// Optional panel-only header decorations. Inline hosts omit these.
	onjump?: (thread: Thread) => void;
	jumpable?: boolean;
	orphaned?: boolean;
	orphanLabel?: string | null;
	// Under its file's header in the panel, the card names only the lines it
	// covers, since the header already names the file.
	scoped?: boolean;
	// The thread the panel keys act on. A pointer press or focus on one of its
	// controls makes this card the current thread.
	focused?: boolean;
	// Whether the focused card draws the cursor, which only the keys need.
	cursorShown?: boolean;
	onfocusrequest?: () => void;
	editorSession?: ThreadEditorSession;
	editorSessionForThread?: (thread: Thread) => ThreadEditorSession;
	// The panel marks a thread whose agent answer the user has not been shown.
	unread?: boolean;
	folds?: ThreadFolds;
	searchQuery?: string;
}

let {
	thread,
	repoPath,
	onedit,
	ondelete,
	confirmDelete = true,
	variant = "panel",
	virtualized = false,
	rangeAttached = false,
	split = false,
	onjump,
	jumpable = false,
	orphaned = false,
	orphanLabel = null,
	scoped = false,
	focused = false,
	cursorShown = false,
	onfocusrequest,
	editorSession,
	editorSessionForThread,
	unread = false,
	folds = new ThreadFolds(),
	searchQuery = "",
}: Props = $props();

// Only the panel shows a thread's replies to the user, so only its cards are
// watched. A folded card draws no replies, so it counts as out of view.
const panelVisibility = reviewVisibility();
const visibility = $derived(variant === "panel" ? panelVisibility : undefined);

const fallbackEditorSession = new ThreadEditorSession();
const editor = $derived(
	editorSessionForThread?.(thread) ?? editorSession ?? fallbackEditorSession,
);
let collapsed = $derived(searchQuery ? false : folds.isCollapsed(thread));

const location = $derived(threadLocation(thread));
const rangeLabel = $derived(
	rangeAttached ? (diffLabel(thread, { split }) ?? undefined) : undefined,
);
const orphanReason = $derived(
	orphanLabel ? orphanLabel[0].toUpperCase() + orphanLabel.slice(1) : null,
);
const keysActOn: KeysActOn = $derived.by(() => {
	if (variant !== "panel") return "none";
	return focused ? "this" : "another";
});

let excerptOpen = $state(false);
let confirmingDelete = $state(false);
let replyComposer: ReturnType<typeof ThreadReplyComposer> | undefined =
	$state();

function toggleFold() {
	if (searchQuery) collapsed = !collapsed;
	else folds.toggle(thread);
}

export function focusReply() {
	// Mount the card's editors before focusing the one this gesture requested.
	if (collapsed) flushSync(toggleFold);
	replyComposer?.focusForWriting();
}

function requestDelete() {
	if (confirmDelete) confirmingDelete = true;
	else ondelete(thread.id);
}

async function requestDeleteReply(replyId: string) {
	const confirmed =
		!confirmDelete ||
		(await ask("Delete this reply? This cannot be undone.", {
			title: "Delete reply",
			kind: "warning",
			okLabel: "Delete",
		}));
	if (confirmed) deleteReply(repoPath, replyId);
}
</script>

<article
	class="comment-card comment-card-{variant}"
	data-thread-id={thread.id}
	data-range-card={rangeLabel === undefined ? undefined : ""}
	tabindex="-1"
	aria-label={rangeLabel}
	aria-current={focused ? "true" : undefined}
	class:comment-card-attached={rangeLabel !== undefined}
	class:comment-card-cursor={focused && cursorShown}
	onpointerdown={onfocusrequest}
	onfocusin={(event) => {
		if (event.target !== event.currentTarget) onfocusrequest?.();
	}}
	class:comment-card-resolved={isSettled(thread.state)}
	class:comment-card-open={!collapsed}
	{@attach collapsed ? undefined : visibility?.cards.watch(thread.id)}
>
	<header
		class="comment-card-header"
		data-thread-heading={rangeLabel !== undefined ? "" : undefined}
	>
		<FoldBar
			noun="thread"
			inset={rangeLabel ? "range" : "thread"}
			{collapsed}
			ontoggle={toggleFold}
		>
			{#if rangeLabel}
				<span
					data-range-label
					class="shrink-0 font-medium text-small text-text-strong"
					>{rangeLabel}</span
				>
			{/if}
			<span class="thread-state-chip contents"
				><StatePill state={thread.state} /></span
			>
			{#if unread}
				<UnreadMark>Unread</UnreadMark>
			{/if}
			{#if variant === "inline"}
				{#if !rangeLabel}
					<ThreadLines {thread} {split} />
				{/if}
			{:else if scoped}
				<ThreadScope {thread} jumpable={jumpable && !orphaned} {onjump} />
			{:else if location !== null}
				<ThreadFileRef
					{thread}
					{location}
					dimmed={orphaned}
					{jumpable}
					{onjump}
				/>
			{/if}
			{#if thread.stale}
				<span class="thread-stale-chip contents"
					><StatePill state="stale" /></span
				>
			{/if}
			{#if orphanReason}
				<span
					class="orphan-badge pointer-events-auto contents"
					title="{orphanReason}. Jump to code is unavailable."
					><StatePill state="orphaned" reason={orphanReason} /></span
				>
			{/if}
			<ThreadLatest {thread} {collapsed} />
			<ThreadActions {thread} {repoPath} {keysActOn} />
		</FoldBar>
	</header>

	{#if !collapsed}
		{#if variant === "panel"}
			<ThreadExcerpt
				{thread}
				dimmed={thread.stale || orphaned}
				bind:open={excerptOpen}
			/>
		{/if}
		<ThreadRoot
			{thread}
			draft={editor.rootEdit}
			{virtualized}
			{onedit}
			ondelete={requestDelete}
		/>
		<ThreadReplies
			{searchQuery}
			replies={thread.replies}
			history={thread.history}
			follows={thread.follows}
			editorSession={editor}
			onreplyedit={(id, text) => editReply(repoPath, id, text)}
			onreplydelete={requestDeleteReply}
			dismissed={thread.state === "dismissed"}
			{virtualized}
			{visibility}
		>
			{#snippet composer()}
				<ThreadReplyComposer
					bind:this={replyComposer}
					{thread}
					{repoPath}
					draft={editor.reply}
					{virtualized}
					{keysActOn}
				/>
			{/snippet}
		</ThreadReplies>
	{/if}

	{#if confirmingDelete}
		<ThreadDeleteBar
			onconfirm={() => ondelete(thread.id)}
			oncancel={() => {
				confirmingDelete = false;
			}}
		/>
	{/if}
</article>

<style>
.comment-card {
	display: flex;
	flex-direction: column;
	border: 1px solid var(--color-border);
	border-radius: var(--radius);
	background: var(--color-comment-card-bg);
	overflow: hidden;
	/* Own the typography so the card renders identically regardless of the
       host's inherited font: the inline diff host and the review panel pass
       different defaults. */
	font-family: var(--font-sans);
	font-size: var(--text-callout);
}
/* The card takes the focus only to hold the keys, and the cursor edge is what
   shows them where they are. */
.comment-card:focus {
	outline: none;
}
.comment-card-cursor {
	border-color: var(--color-border-strong);
}
.comment-card-inline {
	width: 100%;
}
.comment-card-header {
	display: flex;
	min-height: var(--control-h);
	min-width: 0;
	background: var(--color-comment-card-header-bg);
}
.comment-card-attached {
	border-inline-start-width: 2px;
	border-start-start-radius: 0;
}
.comment-card-attached:focus-visible {
	outline: 2px solid var(--color-accent);
	outline-offset: -2px;
}
.comment-card-open .comment-card-header {
	box-shadow: var(--shadow-hairline);
}
/* A settled thread recedes: its header drops the tint an open one carries. */
.comment-card-resolved .comment-card-header {
	background: transparent;
}
</style>
