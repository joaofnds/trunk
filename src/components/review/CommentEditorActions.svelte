<script lang="ts" module>
export type CommentEditorVariant = "framed" | "flush" | "fill" | "footer";
</script>

<script lang="ts">
import type { Snippet } from "svelte";
import type { Delivery } from "../../lib/command-arguments.js";
import { shortcutKeys } from "../../lib/keyboard.js";
import { type BatchChoice, submittedAs } from "../../lib/review/batch.js";
import type {
	CommentAction,
	CommentDraft,
} from "../../lib/review/review-composer.svelte.js";
import Button from "../../lib/ui/Button.svelte";
import Keycap from "../../lib/ui/Keycap.svelte";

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
const submitText = $derived(batch === "join" ? "Add to batch" : submitLabel);
const inFooter = $derived(variant === "footer");
const shared = $derived({
	size: "sm",
	wrap: inFooter,
	tabindex: inFooter ? 0 : undefined,
} as const);

function unavailable(action: CommentAction): boolean {
	if (draft.busy !== null) return draft.busy !== action;

	return !draft.savable && action !== "cancel";
}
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
		{/if}{#each shortcutKeys("↵") as key (key)}
			<Keycap>{key}</Keycap>
		{/each}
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
			disabled={unavailable("cancel")}
			onclick={oncancel}
			>Cancel</Button
		>
		{#if batch === "offer"}
			<Button
				{...shared}
				busy={draft.busy === "hold"}
				disabled={unavailable("hold")}
				onclick={() => onsubmit("hold")}
				>Start a batch</Button
			>
		{/if}
		<Button
			{...shared}
			variant="primary"
			data-testid="comment-submit"
			busy={draft.busy === submits}
			disabled={unavailable(submits)}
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
