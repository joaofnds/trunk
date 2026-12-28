<script lang="ts">
import type { ThreadId } from "../../lib/command-replies.js";
import { asksInPlace } from "../../lib/review/asks-in-place.js";
import { deleteThread } from "../../lib/review/review-comment-actions.js";
import CancelConfirm from "../../lib/ui/CancelConfirm.svelte";

interface Props {
	repoPath: string;
	threadId: ThreadId;
	oncancel: () => void;
}

const { repoPath, threadId, oncancel }: Props = $props();
</script>

<div
	{@attach asksInPlace(() => oncancel())}
	class="flex items-center gap-2 bg-danger-bg shadow-hairline-top py-1 pr-1 pl-3 text-callout text-text"
>
	<span>Delete this thread and its replies? This cannot be undone.</span>
	<span class="flex-1"></span>
	<CancelConfirm
		size="sm"
		cancel={{ onclick: oncancel }}
		confirm={{
			label: "Delete",
			tone: "danger",
			onclick: () => void deleteThread(repoPath, threadId),
		}}
	/>
</div>
