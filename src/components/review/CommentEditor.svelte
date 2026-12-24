<script lang="ts">
import { flushSync, type Snippet } from "svelte";
import type { HTMLTextareaAttributes } from "svelte/elements";
import { externalLinks } from "../../lib/external-links.js";
import { markup } from "../../lib/markup.js";
import {
	onCommentKeys,
	onCommentPaste,
} from "../../lib/review/comment-editor-keys.js";
import { CommentPreview } from "../../lib/review/comment-preview.svelte.js";
import type { CommentAction } from "../../lib/review/review-composer.svelte.js";
import TextArea from "../../lib/ui/TextArea.svelte";
import CommentEditorActions, {
	type CommentEditorVariant,
} from "./CommentEditorActions.svelte";

interface Props {
	text: string;
	/** The field's accessible name. */
	label: string;
	fieldHint?:
		| Pick<HTMLTextareaAttributes, "title" | "aria-keyshortcuts">
		| undefined;
	placeholder: string;
	submitLabel: string;
	submitDisabled: boolean;
	/** The action under way, absent while none is: that action turns its
	 *  spinner, the others are unavailable, and the text holds still. */
	busy: CommentAction | null;
	onsubmit: () => void;
	/** Holds the comment in a new batch rather than sending it, offered beside
	 *  submit while the review holds no batch. */
	onhold?: (() => void) | undefined;
	oncancel: () => void;
	oninput?: (() => void) | undefined;
	/** What Escape does in the text; without it Escape lets go of the focus. */
	onescape?: (() => void) | undefined;
	variant?: CommentEditorVariant;
	/** Rest on one line with no actions until it is clicked or holds text, as a
	 *  thread's reply does, rather than opening focused. */
	collapsible?: boolean;
	/** Inline diff editors take focus from the live edit request. */
	focusOnMount?: boolean;
	/** Hints laid before the submit hint. */
	hint?: Snippet;
}

let {
	text = $bindable(),
	label,
	fieldHint,
	placeholder,
	submitLabel,
	submitDisabled,
	busy,
	onsubmit,
	onhold,
	oncancel,
	oninput,
	onescape,
	variant = "framed",
	collapsible = false,
	focusOnMount = true,
	hint,
}: Props = $props();

let field = $state<HTMLTextAreaElement | null>(null);
let previewPane = $state<HTMLElement | null>(null);
let focused = $state(false);
const preview = new CommentPreview(() => text);
const underway = $derived(busy !== null);
const open = $derived(!collapsible || focused || text !== "" || preview.open);

const keyed = onCommentKeys({
	get underway() {
		return underway;
	},
	get submitDisabled() {
		return submitDisabled;
	},
	submit: () => onsubmit(),
	togglePreview,
	escape: () => {
		if (onescape) onescape();
		else field?.blur();
	},
});
const pasted = onCommentPaste({
	get underway() {
		return underway;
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

<!-- The one place a review comment is written: a new comment, a reply, and the
     edit of either. -->
<div
	class="comment-editor comment-editor-{variant}"
	class:comment-editor-open={open}
	onfocusin={() => (focused = true)}
	{onfocusout}
>
	{#if preview.open}
		<section
			bind:this={previewPane}
			class="comment-editor-preview markdown-body select-text"
			aria-label="Comment preview"
			tabindex="-1"
			use:externalLinks
		>
			{#if text.trim() === ""}
				<p class="text-text-subtle">Nothing to preview</p>
			{:else if preview.html !== null}
				{@html markup(preview.html)}
			{/if}
		</section>
	{/if}
	<div class="comment-editor-grow" data-value={text} hidden={preview.open}>
		<TextArea
			variant="bare"
			bind:ref={field}
			bind:value={text}
			aria-label={label}
			{...fieldHint}
			{placeholder}
			readonly={underway}
			rows={1}
			{oninput}
			onkeydown={keyed}
			onpaste={pasted}
		/>
	</div>
	{#if open}
		<CommentEditorActions
			{variant}
			{submitLabel}
			{submitDisabled}
			{busy}
			previewing={preview.open}
			{hint}
			ontogglepreview={togglePreview}
			oncancel={cancel}
			{onhold}
			{onsubmit}
		/>
	{/if}
</div>

<style>
.comment-editor {
	display: flex;
	flex-direction: column;
	min-width: 0;
	background: var(--color-bg);
}

.comment-editor-framed {
	box-shadow: var(--shadow-field);
	border-radius: var(--radius);
	overflow: hidden;
}

/* The frame is its field's, so it steps up while the field has the focus, as
   a field's own frame does. */
.comment-editor-framed:has(:global(textarea:focus)) {
	box-shadow: var(--shadow-field-focus);
}

.comment-editor-fill {
	flex: 1 1 0;
	min-height: 0;
}

.comment-editor-footer {
	container-type: inline-size;
}

/* The field grows with its text: a hidden copy of the text shares the field's
   grid cell and type, so the cell is as tall as the text, up to a cap past
   which the field scrolls. */
.comment-editor-grow {
	display: grid;
	color: var(--color-text-strong);
	font-family: var(--font-prose);
	font-size: var(--text-body);
	line-height: var(--leading-prose);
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

/* A collapsible editor at rest is one line in a frame of the control height,
   and opens to the full editor once it holds the focus or any text. */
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
