<script lang="ts">
import { displayPath, type FileKey } from "../../lib/files/file-status.js";
import type { ShownBase } from "../../lib/merge/merge-base.svelte.js";
import Button from "../../lib/ui/Button.svelte";
import Dialog from "../../lib/ui/Dialog.svelte";
import StatusLine from "../../lib/ui/StatusLine.svelte";
import TextArea from "../../lib/ui/TextArea.svelte";
import FilePathLabel from "../files/FilePathLabel.svelte";

interface Props {
	base: ShownBase;
	filePath: FileKey;
	wordWrap: boolean;
	onclose: () => void;
}

const { base, filePath, wordWrap, onclose }: Props = $props();

const MAX_ROWS = 24;
const content = $derived(base.step === "read" ? base.content : null);
const text = $derived(content && content.scope !== "empty" ? content.text : "");
const tone = $derived.by(() => {
	if (content !== null) return undefined;

	return base.step === "failed" ? "fault" : "busy";
});
const rows = $derived(
	Math.min(MAX_ROWS, Math.max(2, text.split("\n", MAX_ROWS).length)),
);
</script>

<Dialog
	size="md"
	title={content?.scope === "file"
		? "Merge Base · Full File"
		: `Merge Base · Conflict ${base.conflict}`}
	oncancel={onclose}
>
	<div class="flex flex-col min-w-0 gap-2">
		<div class="flex items-center text-callout text-text-muted"
			><FilePathLabel path={displayPath(filePath)} /></div
		>
		<StatusLine {tone} children={content === null ? standing : undefined} />
		{#if content?.scope === "conflict" || text}
			<div class="merge-base-code bg-bg font-mono text-callout leading-code">
				<TextArea
					variant="code"
					readonly
					wrap={wordWrap ? "soft" : "off"}
					{rows}
					aria-label="Merge base text"
					value={text}
				/>
			</div>
		{:else if content}
			<p class="text-callout text-text-muted"
				>{content.scope === "file" ? "Empty file" : "No lines in the base"}</p
			>
		{/if}
		<div class="flex justify-end"
			><Button size="sm" onclick={onclose}>Close</Button></div
		>
	</div>
</Dialog>

{#snippet standing()}
	{base.step === "failed" ? base.error : "Reading merge base…"}
{/snippet}

<style>
.merge-base-code > :global(textarea) {
	max-height: 60vh;
}
</style>
