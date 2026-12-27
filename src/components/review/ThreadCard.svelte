<script lang="ts">
import { flushSync, type Snippet } from "svelte";
import type { HTMLAttributes } from "svelte/elements";
import type { Thread } from "../../lib/command-replies.js";
import { deleteReply } from "../../lib/review/review-comment-actions.js";
import type { ThreadEditorSession } from "../../lib/review/review-editors.svelte.js";
import { isSettled } from "../../lib/review/review-filter.js";
import type { KeysActOn } from "../../lib/review/review-shortcuts.js";
import { reviewVisibility } from "../../lib/review/review-visibility.svelte.js";
import type { ThreadFolds } from "../../lib/review/thread-folds.svelte.js";
import FoldBar from "./FoldBar.svelte";
import ThreadActions from "./ThreadActions.svelte";
import ThreadDeleteBar from "./ThreadDeleteBar.svelte";
import ThreadLatest from "./ThreadLatest.svelte";
import ThreadReplies from "./ThreadReplies.svelte";
import ThreadReplyComposer from "./ThreadReplyComposer.svelte";
import ThreadRoot from "./ThreadRoot.svelte";

interface Props extends HTMLAttributes<HTMLElement> {
	thread: Thread;
	repoPath: string;
	editor: ThreadEditorSession;
	folds: ThreadFolds;
	searchQuery: string;
	virtualized: boolean;
	keysActOn: KeysActOn;
	/** Its heading names the range of lines the card is joined to. */
	ranged: boolean;
	heading: Snippet;
	excerpt?: Snippet;
}

const {
	thread,
	repoPath,
	editor,
	folds,
	searchQuery,
	virtualized,
	keysActOn,
	ranged,
	heading,
	excerpt,
	class: className,
	...rest
}: Props = $props();

const visibility = reviewVisibility();

let collapsed = $derived(searchQuery ? false : folds.isCollapsed(thread));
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
</script>

<!-- A folded card draws no replies, so it counts as out of view. -->
<article
	{...rest}
	class={[
		"comment-card flex flex-col overflow-hidden border-border bg-comment-card-bg font-sans text-callout leading-normal",
		className,
	]}
	data-thread-id={thread.id}
	data-range-card={ranged ? "" : undefined}
	tabindex="-1"
	class:comment-card-resolved={isSettled(thread.state)}
	class:comment-card-open={!collapsed}
	{@attach collapsed ? undefined : visibility?.cards.watch(thread.id)}
>
	<header
		class="comment-card-header flex min-h-control min-w-0 bg-comment-card-header-bg"
		data-thread-heading={ranged ? "" : undefined}
	>
		<FoldBar
			noun="thread"
			inset={ranged ? "range" : "thread"}
			{collapsed}
			ontoggle={toggleFold}
		>
			{@render heading()}
			<ThreadLatest {thread} {collapsed} />
			<ThreadActions {thread} {repoPath} {keysActOn} />
		</FoldBar>
	</header>

	{#if !collapsed}
		{@render excerpt?.()}
		<ThreadRoot
			{thread}
			{repoPath}
			draft={editor.rootEdit}
			{virtualized}
			ondelete={() => {
				confirmingDelete = true;
			}}
		/>
		<ThreadReplies
			{thread}
			{repoPath}
			{editor}
			{searchQuery}
			{virtualized}
			ondelete={(replyId) => void deleteReply(repoPath, replyId)}
		/>
		<ThreadReplyComposer
			bind:this={replyComposer}
			{thread}
			{repoPath}
			draft={editor.reply}
			{virtualized}
			{keysActOn}
		/>
	{/if}

	{#if confirmingDelete}
		<ThreadDeleteBar
			{repoPath}
			threadId={thread.id}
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
.comment-card[data-cursor],
.comment-card[data-range-card]:focus-visible {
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
