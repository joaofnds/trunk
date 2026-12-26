<script lang="ts" module>
/** What the Escape key does in the field. */
export type EscapeKey = "cancels" | "leaves";
</script>

<script lang="ts">
import { type ComponentProps, flushSync, type Snippet } from "svelte";
import type { Delivery } from "../../lib/command-arguments.js";
import { externalLinks } from "../../lib/external-links.js";
import { markup } from "../../lib/markup.js";
import { type BatchChoice, submittedAs } from "../../lib/review/batch.js";
import {
	onCommentKeys,
	onCommentPaste,
} from "../../lib/review/comment-editor-keys.js";
import { CommentPreview } from "../../lib/review/comment-preview.svelte.js";
import type { CommentDraft } from "../../lib/review/review-composer.svelte.js";
import TextArea from "../../lib/ui/TextArea.svelte";
import CommentEditorActions, {
	type CommentEditorVariant,
} from "./CommentEditorActions.svelte";

interface Props {
	draft: CommentDraft;
	label: string;
	fieldHint?:
		| Pick<ComponentProps<typeof TextArea>, "tooltip" | "aria-keyshortcuts">
		| undefined;
	placeholder: string;
	batch: BatchChoice;
	submitLabel: string;
	onsubmit: (delivery: Delivery) => void;
	oncancel: () => void;
	escapeKey: EscapeKey;
	variant?: CommentEditorVariant;
	collapsible?: boolean;
	focusOnMount?: boolean;
	hint?: Snippet | undefined;
}

const {
	draft,
	label,
	fieldHint,
	placeholder,
	batch,
	submitLabel,
	onsubmit,
	oncancel,
	escapeKey,
	variant = "framed",
	collapsible = false,
	focusOnMount = true,
	hint,
}: Props = $props();

const BOXES: Record<CommentEditorVariant, string> = {
	framed: "overflow-hidden rounded shadow-field",
	fill: "min-h-0 flex-1",
	flush: "",
	footer: "@container",
};

let field = $state<HTMLTextAreaElement | null>(null);
let previewPane = $state<HTMLElement | null>(null);
let focused = $state(false);
const preview = new CommentPreview(() => draft.text);
const open = $derived(
	!collapsible || focused || draft.text !== "" || preview.open,
);

const keyed = onCommentKeys({
	get draft() {
		return draft;
	},
	submit: () => onsubmit(submittedAs(batch)),
	togglePreview,
	escape: () => {
		if (escapeKey === "cancels") cancel();
		else field?.blur();
	},
});
const pasted = onCommentPaste({
	get draft() {
		return draft;
	},
});

$effect(() => {
	if (variant === "footer") previewPane?.focus();
});

$effect(() => {
	if (!collapsible && focusOnMount) focus();
});

export function focus() {
	field?.focus({ preventScroll: !focusOnMount });
}

export function focusForWriting() {
	if (preview.open) flushSync(() => preview.close());
	focus();
}

function togglePreview() {
	if (preview.open) focusForWriting();
	else void preview.show();
}

function cancel() {
	preview.close();
	oncancel();
}

function onfocusout(
	event: FocusEvent & { readonly currentTarget: HTMLElement },
) {
	const entered = event.relatedTarget;
	const inside =
		entered instanceof Node && event.currentTarget.contains(entered);
	if (!inside) focused = false;
}
</script>

<div
	data-testid="comment-editor"
	class={[
		"comment-editor flex min-w-0 flex-col bg-bg",
		`comment-editor-${variant}`,
		BOXES[variant],
	]}
	class:comment-editor-open={open}
	onfocusin={() => (focused = true)}
	{onfocusout}
>
	{#if preview.open}
		<section
			bind:this={previewPane}
			class="comment-editor-preview markdown-body"
			data-prose
			aria-label="Comment preview"
			tabindex="-1"
			use:externalLinks
		>
			{#if draft.text.trim() === ""}
				<p class="text-text-subtle">Nothing to preview</p>
			{:else if preview.html !== null}
				{@html markup(preview.html)}
			{/if}
		</section>
	{/if}
	<div
		class="comment-editor-grow grid text-text-strong font-prose text-body leading-prose"
		data-value={draft.text}
		hidden={preview.open}
	>
		<TextArea
			variant="bare"
			bind:ref={field}
			bind:value={() => draft.text, (text) => draft.write(text)}
			aria-label={label}
			tooltip={fieldHint?.tooltip}
			aria-keyshortcuts={fieldHint?.["aria-keyshortcuts"]}
			{placeholder}
			readonly={draft.busy !== null}
			rows={1}
			onkeydown={keyed}
			onpaste={pasted}
		/>
	</div>
	{#if open}
		<CommentEditorActions
			{draft}
			{variant}
			{batch}
			{submitLabel}
			previewing={preview.open}
			{hint}
			ontogglepreview={togglePreview}
			oncancel={cancel}
			{onsubmit}
		/>
	{/if}
</div>

<style>
.comment-editor-framed:has(:global(textarea:focus)) {
	box-shadow: var(--shadow-field-focus);
}

.comment-editor-grow[hidden] {
	display: none;
}

.comment-editor-preview {
	box-sizing: border-box;
	min-height: calc(20 * var(--u));
	max-height: calc(75 * var(--u));
	overflow-y: auto;
	padding: var(--space-2) var(--space-3);
	color: var(--color-text-strong);
	font-size: var(--text-body);
	line-height: var(--leading-prose);
	overflow-wrap: anywhere;
}

.comment-editor-fill .comment-editor-preview {
	flex: 1 1 0;
	min-height: 0;
	max-height: none;
}

.comment-editor-grow::after {
	content: attr(data-value) " ";
	visibility: hidden;
	white-space: pre-wrap;
	overflow-wrap: anywhere;
	overflow: hidden;
}

.comment-editor-grow > :global(textarea),
.comment-editor-grow::after {
	grid-area: 1 / 1;
	box-sizing: border-box;
	min-height: calc(20 * var(--u));
	max-height: calc(75 * var(--u));
	padding: var(--space-2) var(--space-3);
	border: none;
}

.comment-editor-grow > :global(textarea) {
	overflow-y: auto;
}

.comment-editor-fill .comment-editor-grow {
	flex: 1 1 0;
	min-height: 0;
}

.comment-editor-fill .comment-editor-grow::after,
.comment-editor-footer .comment-editor-grow::after {
	display: none;
}

.comment-editor-fill .comment-editor-grow > :global(textarea) {
	height: 100%;
	min-height: 0;
	max-height: none;
}

.comment-editor-footer .comment-editor-preview,
.comment-editor-footer .comment-editor-grow > :global(textarea) {
	height: calc(16 * var(--u));
	min-height: 0;
}

/* A framed editor sits 4px in from what holds it, so its text and hint start
   8px inside the ring, where an unframed one starts 12px in, as a card does. */
.comment-editor-framed .comment-editor-preview,
.comment-editor-framed .comment-editor-grow > :global(textarea),
.comment-editor-framed .comment-editor-grow::after {
	padding: var(--space-1) var(--space-2);
}

.comment-editor:not(.comment-editor-open) {
	height: var(--control-h);
}
.comment-editor:not(.comment-editor-open) .comment-editor-grow {
	flex: 1 1 0;
	min-height: 0;
	overflow: hidden;
}
.comment-editor:not(.comment-editor-open)
	.comment-editor-grow
	> :global(textarea),
.comment-editor:not(.comment-editor-open) .comment-editor-grow::after {
	min-height: 0;
}
</style>
