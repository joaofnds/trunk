<script lang="ts">
import type { MessageToEdit } from "../../lib/message-editor.js";
import Button from "../../lib/ui/Button.svelte";
import Dialog from "../../lib/ui/Dialog.svelte";
import TextArea from "../../lib/ui/TextArea.svelte";
import { registerUpdateBlocker } from "../../lib/updates/updates-context.js";

let isOpen = $state(false);
let title = $state("");
let text = $state("");
let resolveFn: ((value: string | null) => void) | null = null;

export function open(toEdit: MessageToEdit): Promise<string | null> {
	// Resolve any in-flight promise before reassigning the slot, or a
	// second open() leaks the first resolver and the caller awaits forever.
	resolveFn?.(null);
	title = toEdit.title;
	text = toEdit.message;
	isOpen = true;
	return new Promise((resolve) => {
		resolveFn = resolve;
	});
}

function close(result: string | null) {
	if (!isOpen) return;

	isOpen = false;
	const resolver = resolveFn;
	resolveFn = null;
	resolver?.(result);
}

function handleSubmit() {
	close(text.trim().length === 0 ? null : text);
}

function handleCancel() {
	close(null);
}

function handleKeydown(e: KeyboardEvent) {
	if (e.key === "Escape") {
		e.preventDefault();
		handleCancel();
	} else if (e.key === "Enter" && (e.metaKey || e.ctrlKey)) {
		e.preventDefault();
		handleSubmit();
	}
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

		<div class="flex justify-end gap-2 mt-4">
			<Button onclick={handleCancel}>Cancel</Button>
			<Button variant="primary" onclick={handleSubmit}>Save</Button>
		</div>
	</Dialog>
{/if}
