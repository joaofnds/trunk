<script lang="ts">
import Pencil from "@lucide/svelte/icons/pencil";
import Trash2 from "@lucide/svelte/icons/trash-2";
import { tick } from "svelte";
import type { Thread } from "../../lib/command-replies.js";
import type { DraftText } from "../../lib/review/draft-text.svelte.js";
import { editThread } from "../../lib/review/review-comment-actions.js";
import RowAction from "../../lib/ui/RowAction.svelte";
import CommentEditor from "./CommentEditor.svelte";
import MessageText from "./MessageText.svelte";
import ThreadMessage from "./ThreadMessage.svelte";

interface Props {
	thread: Thread;
	repoPath: string;
	draft: DraftText;
	virtualized: boolean;
	ondelete: () => void;
}

const { thread, repoPath, draft, virtualized, ondelete }: Props = $props();

let editor: ReturnType<typeof CommentEditor> | undefined = $state();

async function openEdit() {
	draft.open(thread.text);
	if (!virtualized) return;

	await tick();
	editor?.focus();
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
			oncancel={() => draft.close()}
			escapeKey="cancels"
		/>
	{:else}
		<MessageText
			of="comment"
			rendered={thread.text_html}
			dimmed={thread.state === "dismissed"}
		/>
	{/if}
</ThreadMessage>
