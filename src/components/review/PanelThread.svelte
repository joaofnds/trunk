<script lang="ts">
import type { Thread } from "../../lib/command-replies.js";
import type { ThreadEditorSession } from "../../lib/review/review-editors.svelte.js";
import type { ThreadFolds } from "../../lib/review/thread-folds.svelte.js";
import StatePill from "./StatePill.svelte";
import ThreadCard from "./ThreadCard.svelte";
import ThreadExcerpt from "./ThreadExcerpt.svelte";
import ThreadScope from "./ThreadScope.svelte";
import UnreadMark from "./UnreadMark.svelte";

interface Props {
	thread: Thread;
	repoPath: string;
	editor: ThreadEditorSession;
	folds: ThreadFolds;
	searchQuery: string;
	unread: boolean;
	/** Why its code cannot be opened, or null while it can. */
	orphanReason: string | null;
	focused: boolean;
	cursorShown: boolean;
	onfocusrequest: () => void;
	onjump: (thread: Thread) => void;
}

const {
	thread,
	repoPath,
	editor,
	folds,
	searchQuery,
	unread,
	orphanReason,
	focused,
	cursorShown,
	onfocusrequest,
	onjump,
}: Props = $props();

let card = $state<ThreadCard>();
let excerptOpen = $state(false);

export function focusReply() {
	card?.focusReply();
}
</script>

<ThreadCard
	bind:this={card}
	{thread}
	{repoPath}
	{editor}
	{folds}
	{searchQuery}
	virtualized={false}
	confirmDelete
	keysActOn={focused ? "this" : "another"}
	ranged={false}
	class="rounded border"
	aria-current={focused ? "true" : undefined}
	data-cursor={focused && cursorShown ? "" : undefined}
	onpointerdown={onfocusrequest}
	onfocusin={(event) => {
		if (event.target !== event.currentTarget) onfocusrequest();
	}}
>
	{#snippet heading()}
		<StatePill state={thread.state} />
		{#if unread}
			<UnreadMark>Unread</UnreadMark>
		{/if}
		<ThreadScope {thread} jumpable={orphanReason === null} {onjump} />
		{#if thread.stale}
			<StatePill state="stale" />
		{/if}
		{#if orphanReason !== null}
			<span
				class="pointer-events-auto inline-flex"
				data-tooltip="{orphanReason}. Jump to code is unavailable."
				><StatePill state="orphaned" reason={orphanReason} /></span
			>
		{/if}
	{/snippet}
	{#snippet excerpt()}
		<ThreadExcerpt
			{thread}
			dimmed={thread.stale || orphanReason !== null}
			bind:open={excerptOpen}
		/>
	{/snippet}
</ThreadCard>
