<script lang="ts" module>
export type CommentEditorVariant = "framed" | "flush" | "footer";
</script>

<script lang="ts">
import type { Snippet } from "svelte";
import type { Delivery } from "../../lib/command-arguments.js";
import { shortcutKeys } from "../../lib/keyboard.js";
import { type BatchChoice, submittedAs } from "../../lib/review/batch.js";
import type { CommentDraft } from "../../lib/review/comment-draft.js";
import Button from "../../lib/ui/Button.svelte";
import Keycaps from "../../lib/ui/Keycaps.svelte";

interface Props {
	draft: CommentDraft;
	variant: CommentEditorVariant;
	batch: BatchChoice;
	submitLabel: string;
	previewing: boolean;
	hint: Snippet | undefined;
	ontogglepreview: () => void;
	oncancel: () => void;
	onsubmit: (delivery: Delivery) => void;
}

const {
	draft,
	variant,
	batch,
	submitLabel,
	previewing,
	hint,
	ontogglepreview,
	oncancel,
	onsubmit,
}: Props = $props();

const submits = $derived(submittedAs(batch));
const submitText = $derived(batch === "join" ? "Add to Batch" : submitLabel);
const inFooter = $derived(variant === "footer");
const shared = $derived({
	size: "sm",
	wrap: inFooter,
} as const);
const held = $derived(draft.busy !== null);
</script>

<footer
	class={[
		"flex flex-wrap items-center gap-2 p-1 shadow-hairline-top",
		variant === "framed" ? "pl-2" : "pl-3",
	]}
>
	<span
		class="comment-editor-hint flex flex-wrap items-center gap-1 text-small text-text-subtle"
		class:in-footer={inFooter}
		>{#if hint}
			{@render hint()}
		{/if}<Keycaps keys={shortcutKeys("↵")} />
		to {submitText.toLowerCase()}</span
	>
	<span class="ml-auto flex min-w-0 flex-wrap items-center justify-end gap-2">
		<Button {...shared} variant="ghost" onclick={ontogglepreview}
			>{previewing ? "Write" : "Preview"}</Button
		>
		<Button
			{...shared}
			variant="ghost"
			busy={draft.busy === "cancel"}
			{held}
			onclick={oncancel}
			>Cancel</Button
		>
		{#if batch === "offer"}
			<Button
				{...shared}
				busy={draft.busy === "hold"}
				{held}
				disabled={!draft.savable}
				onclick={() => onsubmit("hold")}
				>Start a Batch</Button
			>
		{/if}
		<Button
			{...shared}
			variant="primary"
			data-testid="comment-submit"
			busy={draft.busy === submits}
			{held}
			disabled={!draft.savable}
			onclick={() => onsubmit(submits)}
			>{submitText}</Button
		>
	</span>
</footer>

<style>
@container (max-width: 16rem) {
	.comment-editor-hint.in-footer {
		display: none;
	}
}
</style>
