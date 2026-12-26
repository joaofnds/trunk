<script lang="ts">
import type { RebaseMessage } from "../../lib/rebase/rebase-message.svelte.js";
import { getScheduler } from "../../lib/scheduler.js";
import Button from "../../lib/ui/Button.svelte";
import Dialog from "../../lib/ui/Dialog.svelte";
import TextArea from "../../lib/ui/TextArea.svelte";
import TextField from "../../lib/ui/TextField.svelte";

interface Props {
	id: string;
	title: string;
	message: RebaseMessage;
}

const { id, title, message }: Props = $props();

const scheduler = getScheduler();

function selectAll(field: HTMLInputElement) {
	const frame = scheduler.requestFrame(() => {
		field.focus();
		field.select();
	});
	return () => scheduler.cancelFrame(frame);
}
</script>

<Dialog variant="anchored" {id} tabindex={-1} {title}>
	<TextField
		prose
		tabindex={0}
		aria-label="Summary"
		placeholder="Summary (required)"
		bind:value={message.summary}
		{@attach selectAll}
	/>
	<TextArea
		aria-label="Description"
		placeholder="Description (optional)"
		tabindex={0}
		rows={4}
		bind:value={message.body}
	/>
	<div class="flex justify-end gap-2">
		<Button
			size="sm"
			variant="success"
			disabled={!message.complete}
			onclick={() => message.update()}
			>Update Message</Button
		>
		<Button size="sm" onclick={() => message.close()}>Cancel</Button>
	</div>
</Dialog>
