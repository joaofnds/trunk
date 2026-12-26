<script lang="ts">
import type { Delivery } from "../../lib/command-arguments.js";
import type { Thread } from "../../lib/command-replies.js";
import type { DraftText } from "../../lib/draft-text.svelte.js";
import { addReply } from "../../lib/review/review-comment-actions.js";
import {
	type KeysActOn,
	REVIEW_KEYS,
	shortcutHint,
} from "../../lib/review/review-shortcuts.js";
import CommentEditor from "./CommentEditor.svelte";

interface Props {
	thread: Thread;
	repoPath: string;
	draft: DraftText;
	virtualized: boolean;
	keysActOn: KeysActOn;
}

let { thread, repoPath, draft, virtualized, keysActOn }: Props = $props();

let editor: ReturnType<typeof CommentEditor> | undefined = $state();

export function focusForWriting() {
	editor?.focusForWriting();
}

async function submit(delivery: Delivery) {
	const id = thread.id;
	await draft.save(delivery, (text) => addReply(repoPath, id, text, delivery));
}
</script>

<div
	class="thread-reply-composer flex flex-wrap items-center gap-2 px-1 py-2"
	data-thread-composer
>
	<CommentEditor
		bind:this={editor}
		bind:text={draft.text}
		label="Reply"
		fieldHint={shortcutHint("Write a reply", REVIEW_KEYS.reply, keysActOn)}
		placeholder="Reply…"
		batchHeld={thread.batch_held}
		submitLabel="Reply"
		submitDisabled={!draft.savable}
		busy={draft.saving}
		onsubmit={(delivery) => void submit(delivery)}
		oncancel={() => draft.close()}
		focusOnMount={!virtualized}
		collapsible
	/>
</div>

<style>
.thread-reply-composer {
	box-shadow: inset 0 1px 0 var(--color-border);
}
.thread-reply-composer > :global(.comment-editor) {
	flex: 1 1 calc(40 * var(--u));
}
.thread-reply-composer > :global(.comment-editor-open) {
	flex-basis: 100%;
}
</style>
