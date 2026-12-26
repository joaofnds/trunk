<script module lang="ts">
/** What joins a card to the lines of its range: the range's edge drawn on down
 *  beside it, or a border of its own where another range has the edge. */
export type RangeAttachment = "edge" | "active-edge" | "border";

const ATTACHED_FRAME: Readonly<Record<RangeAttachment, string>> = {
	// A start border beside the edge would notch it where the borders meet.
	edge: "rounded-e border-y border-e",
	"active-edge": "rounded-e border-y border-e",
	border: "rounded rounded-ss-none border border-s-2",
};
</script>

<script lang="ts">
import { flushSync } from "svelte";
import type { ReplyId, Thread, ThreadId } from "../../lib/command-replies.js";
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
	onedit: (id: ThreadId, text: string) => Promise<boolean>;
	ondelete: (id: ThreadId) => void;
	confirmDelete: boolean;
	variant: "panel" | "inline";
	virtualized?: boolean;
	attachment?: RangeAttachment | undefined;
	split?: boolean | undefined;
	onjump?: (thread: Thread) => void;
	jumpable?: boolean;
	orphaned?: boolean;
	orphanLabel?: string | null;
	scoped?: boolean;
	focused?: boolean;
	cursorShown?: boolean;
	onfocusrequest?: () => void;
	editorSessionForThread: ((thread: Thread) => ThreadEditorSession) | undefined;
	unread?: boolean;
	folds?: ThreadFolds;
	searchQuery?: string;
}

let {
	thread,
	repoPath,
	onedit,
	ondelete,
	confirmDelete,
	variant,
	virtualized = false,
	attachment,
	split = false,
	onjump,
	jumpable = false,
	orphaned = false,
	orphanLabel = null,
	scoped = false,
	focused = false,
	cursorShown = false,
	onfocusrequest,
	editorSessionForThread,
	unread = false,
	folds = new ThreadFolds(),
	searchQuery = "",
}: Props = $props();

// A folded card draws no replies, so it counts as out of view.
const panelVisibility = reviewVisibility();
const visibility = $derived(variant === "panel" ? panelVisibility : undefined);

const fallbackEditorSession = new ThreadEditorSession();
const editor = $derived(
	editorSessionForThread?.(thread) ?? fallbackEditorSession,
);
let collapsed = $derived(searchQuery ? false : folds.isCollapsed(thread));

const location = $derived(threadLocation(thread));
const rangeLabel = $derived(
	attachment ? (diffLabel(thread, { split }) ?? undefined) : undefined,
);
const orphanReason = $derived(
	orphanLabel
		? orphanLabel.charAt(0).toUpperCase() + orphanLabel.slice(1)
		: null,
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

async function requestDeleteReply(replyId: ReplyId) {
	if (confirmDelete) {
		const confirmed = await ask("Delete this reply? This cannot be undone.", {
			title: "Delete reply",
			kind: "warning",
			okLabel: "Delete",
		});
		if (!confirmed) return;
	}

	void deleteReply(repoPath, replyId);
}
</script>

<article
	class={[
		"comment-card flex flex-col overflow-hidden border-border bg-comment-card-bg font-sans text-callout leading-normal",
		variant === "inline" && "w-full",
		attachment !== undefined && rangeLabel !== undefined
			? ["comment-card-attached", ATTACHED_FRAME[attachment]]
			: "rounded border",
	]}
	data-thread-id={thread.id}
	data-range-card={rangeLabel === undefined ? undefined : ""}
	tabindex="-1"
	aria-label={rangeLabel}
	aria-current={focused ? "true" : undefined}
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
		class="comment-card-header flex min-h-control min-w-0 bg-comment-card-header-bg"
		data-thread-heading={rangeLabel === undefined ? undefined : ""}
	>
		<FoldBar
			noun="thread"
			inset={rangeLabel ? "range" : "thread"}
			{collapsed}
			ontoggle={toggleFold}
		>
			{#if rangeLabel}
				<span
					class={[
						"shrink-0 text-small",
						attachment === "active-edge"
							? "font-semibold text-info"
							: "font-medium text-text-strong",
					]}
					>{rangeLabel}</span
				>
			{/if}
			<span data-testid="thread-state" class="contents"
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
				<span data-testid="thread-stale" class="contents"
					><StatePill state="stale" /></span
				>
			{/if}
			{#if orphanReason}
				<span
					data-testid="thread-orphaned"
					class="pointer-events-auto contents"
					data-tooltip="{orphanReason}. Jump to code is unavailable."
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
.comment-card:focus {
	outline: none;
}
.comment-card-cursor,
.comment-card-attached:focus-visible {
	outline: 2px solid var(--color-accent);
	outline-offset: -2px;
}
.comment-card-open .comment-card-header {
	box-shadow: var(--shadow-hairline);
}
.comment-card-resolved .comment-card-header {
	background: transparent;
}
</style>
