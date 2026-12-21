<script lang="ts">
import { flushSync, type Snippet } from "svelte";
import type { HTMLTextareaAttributes } from "svelte/elements";
import { reportErrorToast } from "../../lib/error-report.js";
import { externalLinks } from "../../lib/external-links.js";
import { safeInvoke } from "../../lib/invoke.js";
import { shortcutModifier } from "../../lib/keyboard.js";
import {
	continueList,
	type FieldState,
	linkSelection,
	pasteAsLink,
	prefixLines,
	type TextEdit,
	wrapSelection,
} from "../../lib/markdown-editing.js";
import { type Markup, markup } from "../../lib/markup.js";
import type { CommentAction } from "../../lib/review-editors.svelte.js";
import Button from "../../lib/ui/Button.svelte";
import Keycap from "../../lib/ui/Keycap.svelte";
import TextArea from "../../lib/ui/TextArea.svelte";

interface Props {
	text: string;
	/** The field's accessible name. */
	label: string;
	fieldHint?: Pick<HTMLTextareaAttributes, "title" | "aria-keyshortcuts">;
	placeholder: string;
	submitLabel: string;
	submitDisabled: boolean;
	/** The action under way, absent while none is: that action turns its
	 *  spinner, the others are unavailable, and the text holds still. */
	busy?: CommentAction | null;
	onsubmit: () => void;
	/** Holds the comment in a new batch rather than sending it, offered beside
	 *  submit while the review holds no batch. */
	onhold?: () => void;
	oncancel: () => void;
	oninput?: () => void;
	/** What Escape does in the text; without it Escape lets go of the focus. */
	onescape?: () => void;
	/** `framed` draws its own box, `flush` lies inside a card that frames it,
	 *  `fill` takes the slack in a fixed-height card and `footer` bounds its
	 *  own writing area. */
	variant?: "framed" | "flush" | "fill" | "footer";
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
	busy = null,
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
const underway = $derived(busy !== null);
let previewPane = $state<HTMLElement | null>(null);
let focused = $state(false);
let preview = $state.raw<{ text: string; html: Markup | null } | null>(null);
const inFooter = $derived(variant === "footer");
const footerTabIndex = $derived(inFooter ? 0 : undefined);
const open = $derived(
	!collapsible || focused || text !== "" || preview !== null,
);

$effect(() => {
	// Submitting or cancelling a reply clears the draft while leaving this editor mounted.
	if (preview && preview.text !== text) preview = null;
});

$effect(() => {
	if (inFooter) previewPane?.focus();
});

export function focus() {
	field?.focus({ preventScroll: !focusOnMount });
}

export function focusForWriting() {
	if (preview)
		flushSync(() => {
			preview = null;
		});
	focus();
}

function cancel() {
	preview = null;
	oncancel();
}

$effect(() => {
	if (!collapsible && focusOnMount) focus();
});

function fieldState(node: HTMLTextAreaElement): FieldState {
	return {
		value: node.value,
		selectionStart: node.selectionStart,
		selectionEnd: node.selectionEnd,
	};
}

// Inserting through the editing command keeps the edit on the field's undo
// stack. Where the engine has no such command the text is set directly.
function apply(node: HTMLTextAreaElement, edit: TextEdit) {
	node.setSelectionRange(edit.start, edit.end);
	const inserted =
		edit.text === ""
			? document.execCommand?.("delete")
			: document.execCommand?.("insertText", false, edit.text);
	if (!inserted) {
		node.setRangeText(edit.text, edit.start, edit.end);
		node.dispatchEvent(new Event("input", { bubbles: true }));
	}
	node.setSelectionRange(edit.selectionStart, edit.selectionEnd);
}

// The preview is the backend's render of the text, the same one a submitted
// comment's card shows, so the two cannot disagree.
async function togglePreview() {
	if (preview) {
		focusForWriting();
		return;
	}

	const request = { text, html: null };
	preview = request;
	if (request.text.trim() === "") return;
	try {
		const html = await safeInvoke<Markup>("render_comment_preview", {
			text: request.text,
		});
		if (preview === request) preview = { text: request.text, html };
	} catch (error) {
		if (preview !== request) return;
		reportErrorToast(error, "Preview failed");
		preview = null;
	}
}

function shortcutEdit(
	event: KeyboardEvent,
	state: FieldState,
): TextEdit | null {
	if (event.shiftKey) {
		if (event.code === "Digit7") return prefixLines(state, "1. ");
		if (event.code === "Digit8") return prefixLines(state, "- ");
		if (event.code === "Period") return prefixLines(state, "> ");
		return null;
	}
	switch (event.key.toLowerCase()) {
		case "b":
			return wrapSelection(state, "**");
		case "i":
			return wrapSelection(state, "_");
		case "e":
			return wrapSelection(state, "`");
		case "k":
			return linkSelection(state);
		default:
			return null;
	}
}

function onkeydown(event: KeyboardEvent) {
	if (event.isComposing) return;
	const node = event.currentTarget as HTMLTextAreaElement;
	const command = shortcutModifier(event);

	if (event.key === "Escape") {
		event.preventDefault();
		if (underway) return;
		if (onescape) onescape();
		else node.blur();
		return;
	}

	if (event.key === "Enter" && (event.metaKey || event.ctrlKey)) {
		event.preventDefault();
		if (!submitDisabled && !underway) onsubmit();
		return;
	}

	if (underway) return;

	if (event.key === "Enter") {
		if (event.shiftKey || event.altKey) return;
		const edit = continueList(fieldState(node));
		if (!edit) return;
		event.preventDefault();
		apply(node, edit);
		return;
	}

	if (!command || event.altKey) return;
	if (event.shiftKey && event.code === "KeyP") {
		event.preventDefault();
		event.stopPropagation();
		void togglePreview();
		return;
	}

	const edit = shortcutEdit(event, fieldState(node));
	if (!edit) return;
	event.preventDefault();
	event.stopPropagation();
	apply(node, edit);
}

function onfocusout(event: FocusEvent) {
	const root = event.currentTarget as HTMLElement;
	if (!root.contains(event.relatedTarget as Node | null)) focused = false;
}

function onpaste(event: ClipboardEvent) {
	if (underway) return;
	const node = event.currentTarget as HTMLTextAreaElement;
	const pasted = event.clipboardData?.getData("text/plain") ?? "";
	const edit = pasteAsLink(fieldState(node), pasted);
	if (!edit) return;
	event.preventDefault();
	apply(node, edit);
}
</script>

<!--
	The one place a review comment is written: a new comment, a reply, and the
	edit of either. Enter starts a new line, and a list goes on to its next item;
	Cmd+Enter submits; Cmd+B, I, E and K write bold, italic, code and a link;
	Cmd+Shift+P shows the comment as it will render, as GitHub's comment box does.
-->
<div
	class="comment-editor comment-editor-{variant}"
	class:comment-editor-open={open}
	onfocusin={() => (focused = true)}
	{onfocusout}
>
	{#if preview}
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
	<div class="comment-editor-grow" data-value={text} hidden={preview !== null}>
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
			{onkeydown}
			{onpaste}
		/>
	</div>
	{#if open}
		<footer class="comment-editor-actions">
			<span class="comment-editor-hint"
				>{#if hint}
					{@render hint()}
				{/if}<Keycap>⌘</Keycap><Keycap>↵</Keycap>
				to {submitLabel.toLowerCase()}</span
			>
			<span class="comment-editor-buttons ml-auto flex items-center gap-2">
				<Button
					size="sm"
					variant="ghost"
					wrap={inFooter}
					tabindex={footerTabIndex}
					onclick={() => void togglePreview()}
					>{preview ? "Write" : "Preview"}</Button
				>
				<Button
					size="sm"
					variant="ghost"
					wrap={inFooter}
					tabindex={footerTabIndex}
					busy={busy === "cancel"}
					disabled={underway && busy !== "cancel"}
					onclick={cancel}
					>Cancel</Button
				>
				{#if onhold}
					<Button
						size="sm"
						wrap={inFooter}
						tabindex={footerTabIndex}
						busy={busy === "hold"}
						disabled={underway ? busy !== "hold" : submitDisabled}
						onclick={onhold}
						>Start a batch</Button
					>
				{/if}
				<Button
					size="sm"
					variant="primary"
					wrap={inFooter}
					tabindex={footerTabIndex}
					data-testid="comment-submit"
					busy={busy === "submit"}
					disabled={underway ? busy !== "submit" : submitDisabled}
					onclick={onsubmit}
					>{submitLabel}</Button
				>
			</span>
		</footer>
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

.comment-editor-footer .comment-editor-buttons {
	flex-wrap: wrap;
	justify-content: flex-end;
	min-width: 0;
}

@container (max-width: 16rem) {
	.comment-editor-footer .comment-editor-hint {
		display: none;
	}
}

.comment-editor-actions {
	display: flex;
	flex-wrap: wrap;
	align-items: center;
	gap: var(--space-2);
	padding: var(--space-1) var(--space-1) var(--space-1) var(--space-3);
	box-shadow: inset 0 1px 0 var(--color-border);
}

/* A framed editor sits 4px in from what holds it, so its text and hint start
   8px inside the ring, where an unframed one starts 12px in, as a card does. */
.comment-editor-framed .comment-editor-preview,
.comment-editor-framed .comment-editor-grow > :global(textarea),
.comment-editor-framed .comment-editor-grow::after {
	padding: var(--space-1) var(--space-2);
}
.comment-editor-framed .comment-editor-actions {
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
