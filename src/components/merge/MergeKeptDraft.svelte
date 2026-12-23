<script lang="ts">
import { copyText } from "../../lib/clipboard.js";
import type { KeptDraft } from "../../lib/merge/merge-file.svelte.js";
import Button from "../../lib/ui/Button.svelte";
import TextArea from "../../lib/ui/TextArea.svelte";
import FilePathLabel from "../files/FilePathLabel.svelte";

interface Props {
	draft: KeptDraft;
	/** Whether the file still has conflicts to open once the draft is gone. */
	reopens: boolean;
	onclose: () => void;
	onretry: () => void;
	ondiscard: () => void;
}

const { draft, reopens, onclose, onretry, ondiscard }: Props = $props();
</script>

<section
	class="flex flex-1 min-h-0 flex-col gap-2 p-2"
	aria-label="Recover merge draft"
>
	<div class="flex items-center justify-between gap-2">
		<span class="text-callout text-text"
			><FilePathLabel path={draft.path} /></span
		>
		<Button size="sm" aria-label="Close merge editor" onclick={onclose}
			>Close</Button
		>
	</div>
	<p class="text-body text-text"
		>{draft.reason} Your previous Output is available to copy.</p
	>
	<div class="flex-1 min-h-0 bg-bg font-mono text-callout leading-code">
		<TextArea
			variant="code"
			fill
			readonly
			aria-label="Previous merge draft"
			value={draft.text}
		/>
	</div>
	<div class="flex flex-wrap justify-end gap-2">
		{#if draft.retryable}
			<Button size="sm" onclick={onretry}>Retry</Button>
		{/if}
		<Button size="sm" onclick={() => copyText(draft.text, "merge draft")}
			>Copy draft</Button
		>
		<Button size="sm" onclick={ondiscard}
			>{reopens ? "Discard draft and reopen" : "Discard draft"}</Button
		>
	</div>
</section>
