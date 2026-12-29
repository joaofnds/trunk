<script lang="ts">
import type { MessageToEdit } from "../../lib/message-editor.js";
import CancelConfirm from "../../lib/ui/CancelConfirm.svelte";
import Dialog from "../../lib/ui/Dialog.svelte";
import TextArea from "../../lib/ui/TextArea.svelte";
import { registerUpdateBlocker } from "../../lib/updates/updates-context.js";

let isOpen = $state(false);
let title = $state("");
let text = $state("");
const blank = $derived(text.trim() === "");
let resolveMessage: ((value: string | null) => void) | null = null;

export function open(toEdit: MessageToEdit): Promise<string | null> {
	// Resolve any in-flight promise before reassigning the slot, or a
	// second open() leaks the first resolver and the caller awaits forever.
	resolveMessage?.(null);
	title = toEdit.title;
	text = toEdit.message;
	isOpen = true;

	return new Promise((resolve) => {
		resolveMessage = resolve;
	});
}

function close(result: string | null) {
	if (!isOpen) return;

	isOpen = false;
	const resolver = resolveMessage;
	resolveMessage = null;
	resolver?.(result);
}

function handleSubmit() {
	if (!blank) close(text);
}

function handleCancel() {
	close(null);
}

function handleKeydown(event: KeyboardEvent) {
	if (event.key !== "Enter" || !(event.metaKey || event.ctrlKey)) return;

	event.preventDefault();
	handleSubmit();
}

registerUpdateBlocker(() =>
	isOpen
		? "Finish or cancel the commit message editor before restarting."
		: null,
);
</script>

{#if isOpen}
	<Dialog
		{title}
		size="md"
		data-testid="message-editor"
		oncancel={handleCancel}
	>
		<TextArea
			aria-label={title}
			rows={10}
			bind:value={text}
			onkeydown={handleKeydown}
		/>

		{#snippet actions()}
			<CancelConfirm
				cancel={{ onclick: handleCancel }}
				confirm={{
					label: "Commit",
					disabled: blank,
					onclick: handleSubmit,
				}}
			/>
		{/snippet}
	</Dialog>
{/if}
