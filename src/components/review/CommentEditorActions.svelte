<script lang="ts" module>
/** `framed` draws its own box, `flush` lies inside a card that frames it,
 *  `fill` takes the slack in a fixed-height card and `footer` bounds its own
 *  writing area. */
export type CommentEditorVariant = "framed" | "flush" | "fill" | "footer";
</script>

<script lang="ts">
import type { Snippet } from "svelte";
import type { CommentAction } from "../../lib/review/review-composer.svelte.js";
import Button from "../../lib/ui/Button.svelte";
import Keycap from "../../lib/ui/Keycap.svelte";

interface Props {
	variant: CommentEditorVariant;
	submitLabel: string;
	submitDisabled: boolean;
	/** The action under way, or null while none is. */
	busy: CommentAction | null;
	previewing: boolean;
	hint: Snippet | undefined;
	ontogglepreview: () => void;
	oncancel: () => void;
	onhold: (() => void) | undefined;
	onsubmit: () => void;
}

let {
	variant,
	submitLabel,
	submitDisabled,
	busy,
	previewing,
	hint,
	ontogglepreview,
	oncancel,
	onhold,
	onsubmit,
}: Props = $props();

const inFooter = $derived(variant === "footer");
const shared = $derived({
	size: "sm",
	wrap: inFooter,
	tabindex: inFooter ? 0 : undefined,
} as const);

function unavailable(action: CommentAction): boolean {
	if (busy !== null) return busy !== action;

	return submitDisabled && action !== "cancel";
}
</script>

<footer class={["comment-editor-actions", { framed: variant === "framed" }]}>
	<span class="comment-editor-hint" class:in-footer={inFooter}
		>{#if hint}
			{@render hint()}
		{/if}<Keycap>⌘</Keycap><Keycap>↵</Keycap>
		to {submitLabel.toLowerCase()}</span
	>
	<span
		class="buttons ml-auto flex items-center gap-2"
		class:in-footer={inFooter}
	>
		<Button {...shared} variant="ghost" onclick={ontogglepreview}
			>{previewing ? "Write" : "Preview"}</Button
		>
		<Button
			{...shared}
			variant="ghost"
			busy={busy === "cancel"}
			disabled={unavailable("cancel")}
			onclick={oncancel}
			>Cancel</Button
		>
		{#if onhold}
			<Button
				{...shared}
				busy={busy === "hold"}
				disabled={unavailable("hold")}
				onclick={onhold}
				>Start a batch</Button
			>
		{/if}
		<Button
			{...shared}
			variant="primary"
			data-testid="comment-submit"
			busy={busy === "submit"}
			disabled={unavailable("submit")}
			onclick={onsubmit}
			>{submitLabel}</Button
		>
	</span>
</footer>

<style>
.comment-editor-actions {
	display: flex;
	flex-wrap: wrap;
	align-items: center;
	gap: var(--space-2);
	padding: var(--space-1) var(--space-1) var(--space-1) var(--space-3);
	box-shadow: inset 0 1px 0 var(--color-border);
}

.comment-editor-actions.framed {
	padding-left: var(--space-2);
}

.comment-editor-hint {
	display: flex;
	flex-wrap: wrap;
	align-items: center;
	gap: var(--space-1);
	color: var(--color-text-subtle);
	font-size: var(--text-small);
	line-height: var(--text-small--line-height);
}

.buttons.in-footer {
	flex-wrap: wrap;
	justify-content: flex-end;
	min-width: 0;
}

@container (max-width: 16rem) {
	.comment-editor-hint.in-footer {
		display: none;
	}
}
</style>
