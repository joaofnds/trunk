<script lang="ts">
import Pencil from "@lucide/svelte/icons/pencil";
import Trash2 from "@lucide/svelte/icons/trash-2";
import { tick } from "svelte";
import type { Thread } from "../../lib/command-replies.js";
import { externalLinks } from "../../lib/external-links.js";
import { markup } from "../../lib/markup.js";
import type { DraftText } from "../../lib/review/draft-text.svelte.js";
import { editThread } from "../../lib/review/review-comment-actions.js";
import {
	linkCommitReferences,
	reviewCommitLinks,
} from "../../lib/review/review-commit-links.svelte.js";
import RowAction from "../../lib/ui/RowAction.svelte";
import CommentEditor from "./CommentEditor.svelte";
import ThreadMessage from "./ThreadMessage.svelte";

interface Props {
	thread: Thread;
	repoPath: string;
	draft: DraftText;
	virtualized: boolean;
	ondelete: () => void;
}

const { thread, repoPath, draft, virtualized, ondelete }: Props = $props();

const commitLinks = reviewCommitLinks();
let editor: ReturnType<typeof CommentEditor> | undefined = $state();

async function openEdit() {
	draft.open(thread.text);
	if (!virtualized) return;

	await tick();
	editor?.focus();
}

function cancelEdit() {
	draft.close();
}

async function saveEdit() {
	const id = thread.id;
	await draft.save("send", (text) => editThread(repoPath, id, text));
}
</script>

<ThreadMessage
	channel={thread.channel}
	createdAt={thread.created_at}
	pending={thread.pending}
>
	{#snippet actions()}
		{#if !draft.editing}
			<RowAction size="compact" aria-label="Edit comment" onclick={openEdit}>
				<Pencil size={12} aria-hidden="true" />
			</RowAction>
			<RowAction
				size="compact"
				tone="destructive"
				aria-label="Delete comment"
				onclick={ondelete}
			>
				<Trash2 size={12} aria-hidden="true" />
			</RowAction>
		{/if}
	{/snippet}
	{#if draft.editing}
		<CommentEditor
			bind:this={editor}
			{draft}
			focusOnMount={!virtualized}
			label="Edit comment"
			placeholder="Leave a comment"
			batch="none"
			submitLabel="Save"
			onsubmit={saveEdit}
			oncancel={cancelEdit}
			escapeKey="cancels"
		/>
	{:else}
		<div
			class="comment-card-text markdown-body"
			class:comment-card-text-dim={thread.state === "dismissed"}
			data-prose
			data-thread-root-body
			use:externalLinks
			{@attach linkCommitReferences(commitLinks, {
				source: markup(thread.text_html),
			})}
			>{@html markup(thread.text_html)}</div
		>
	{/if}
</ThreadMessage>

<style>
.comment-card-text {
	color: var(--color-text-strong);
	font-family: var(--font-prose);
	font-size: var(--text-body);
	line-height: var(--leading-prose);
	overflow-wrap: anywhere;
}
.comment-card-text-dim {
	color: var(--color-text-subtle);
}
</style>
