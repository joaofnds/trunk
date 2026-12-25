<script lang="ts">
import type { Thread } from "../../lib/command-replies.js";
import type { DraftText, SendAction } from "../../lib/draft-text.svelte.js";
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

async function submit(action: SendAction) {
	const { id, batch_held } = thread;
	const held = action === "hold" || batch_held;
	await draft.send(action, (text) =>
		addReply(repoPath, id, text, held ? "hold" : "send"),
	);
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
		submitLabel={thread.batch_held ? "Add to batch" : "Reply"}
		submitDisabled={!draft.valid || draft.sending !== null}
		busy={draft.sending}
		onsubmit={() => void submit("submit")}
		onhold={thread.batch_held ? undefined : () => void submit("hold")}
		oncancel={() => draft.close()}
		focusOnMount={!virtualized}
		collapsible
	/>
</div>

<style>
/* The reply field, then the send actions on the same line while the field
   rests, and on their own line once it opens to write. */
.thread-reply-composer {
	box-shadow: inset 0 1px 0 var(--color-border);
}
/* The field keeps room to type in, and the actions wrap under it in a pane too
   narrow for both. */
.thread-reply-composer > :global(.comment-editor) {
	flex: 1 1 calc(40 * var(--u));
}
.thread-reply-composer > :global(.comment-editor-open) {
	flex-basis: 100%;
}
</style>
