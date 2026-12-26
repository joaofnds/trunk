<script lang="ts">
import Pencil from "@lucide/svelte/icons/pencil";
import Trash2 from "@lucide/svelte/icons/trash-2";
import { tick } from "svelte";
import type { Reply } from "../../lib/command-replies.js";
import { editReply } from "../../lib/review/review-comment-actions.js";
import type { ThreadEditorSession } from "../../lib/review/review-editors.svelte.js";
import RowAction from "../../lib/ui/RowAction.svelte";
import CommentEditor from "./CommentEditor.svelte";
import MessageText from "./MessageText.svelte";
import ThreadMessage from "./ThreadMessage.svelte";

interface Props {
	reply: Reply;
	repoPath: string;
	editor: ThreadEditorSession;
	dimmed: boolean;
	virtualized: boolean;
	ondelete: () => void;
}

const { reply, repoPath, editor, dimmed, virtualized, ondelete }: Props =
	$props();

const draft = $derived(editor.replyEdit);
const editing = $derived(editor.editingReplyId === reply.id);
const saving = $derived(draft.busy !== null);
let commentEditor: ReturnType<typeof CommentEditor> | undefined = $state();

async function openEdit() {
	editor.editReply(reply.id, reply.text);
	if (!virtualized) return;

	await tick();
	commentEditor?.focus();
}

async function saveEdit() {
	const id = reply.id;
	await draft.save("send", (text) => editReply(repoPath, id, text));
}
</script>

<ThreadMessage
	channel={reply.channel}
	createdAt={reply.created_at}
	pending={reply.pending}
>
	{#snippet actions()}
		{#if reply.channel === "human" && !editing}
			<RowAction
				size="compact"
				aria-label="Edit reply"
				disabled={saving}
				onclick={openEdit}
			>
				<Pencil size={12} aria-hidden="true" />
			</RowAction>
		{/if}
		<RowAction
			size="compact"
			tone="destructive"
			aria-label="Delete reply"
			disabled={saving}
			onclick={ondelete}
		>
			<Trash2 size={12} aria-hidden="true" />
		</RowAction>
	{/snippet}
	{#if editing}
		<CommentEditor
			bind:this={commentEditor}
			{draft}
			focusOnMount={!virtualized}
			label="Edit reply"
			placeholder="Leave a reply"
			batch="none"
			submitLabel="Save"
			onsubmit={saveEdit}
			oncancel={() => draft.close()}
			escapeKey="cancels"
		/>
	{:else}
		<MessageText of="reply" rendered={reply.text_html} {dimmed} />
	{/if}
</ThreadMessage>
