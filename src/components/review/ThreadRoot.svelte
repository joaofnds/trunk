<script lang="ts">
// The comment a thread starts with, and the editor that rewrites it.

import Pencil from "@lucide/svelte/icons/pencil";
import Trash2 from "@lucide/svelte/icons/trash-2";
import { tick } from "svelte";
import type { Thread, ThreadId } from "../../lib/command-replies.js";
import type { Draft } from "../../lib/draft.svelte.js";
import { externalLinks } from "../../lib/external-links.js";
import { markup } from "../../lib/markup.js";
import {
	linkCommitReferences,
	reviewCommitLinks,
} from "../../lib/review/review-commit-links.svelte.js";
import RowAction from "../../lib/ui/RowAction.svelte";
import CommentEditor from "./CommentEditor.svelte";
import ThreadMessage from "./ThreadMessage.svelte";

interface Props {
	thread: Thread;
	draft: Draft;
	virtualized: boolean;
	/** Resolves to whether the edit was saved, which ends the editing. */
	onedit: (id: ThreadId, text: string) => Promise<boolean>;
	ondelete: () => void;
}

let { thread, draft, virtualized, onedit, ondelete }: Props = $props();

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
	const { id } = thread;
	await draft.send("submit", (text) => onedit(id, text));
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
			bind:text={draft.text}
			focusOnMount={!virtualized}
			label="Edit comment"
			placeholder="Leave a comment"
			submitLabel="Save"
			submitDisabled={!draft.valid || draft.sending !== null}
			busy={draft.sending}
			onsubmit={saveEdit}
			oncancel={cancelEdit}
			onescape={cancelEdit}
		/>
	{:else}
		<div
			class="comment-card-text markdown-body select-text"
			class:comment-card-text-dim={thread.state === "dismissed"}
			data-thread-root-body
			use:externalLinks
			{@attach linkCommitReferences(commitLinks, markup(thread.text_html))}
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
