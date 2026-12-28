<script lang="ts" module>
export type EscapeKey = "cancels" | "leaves";
</script>

<script lang="ts">
import { type ComponentProps, flushSync, type Snippet } from "svelte";
import type { Delivery } from "../../lib/command-arguments.js";
import { externalLinks } from "../../lib/external-links.js";
import { markup } from "../../lib/markup.js";
import { type BatchChoice, submittedAs } from "../../lib/review/batch.js";
import type { CommentDraft } from "../../lib/review/comment-draft.js";
import {
	onCommentKeys,
	onCommentPaste,
} from "../../lib/review/comment-editor-keys.js";
import { CommentPreview } from "../../lib/review/comment-preview.svelte.js";
import { proseTooltips } from "../../lib/tooltip/prose-tooltips.js";
import TextArea, { AREA_INSETS } from "../../lib/ui/TextArea.svelte";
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
	framed: "framed overflow-clip rounded shadow-field",
	flush: "",
	footer: "@container",
};

const BODIES: Record<CommentEditorVariant, string> = {
	framed: "body-growing",
	flush: "body-growing",
	footer: "body-docked",
};

let field = $state<HTMLTextAreaElement | null>(null);
let previewPane = $state<HTMLElement | null>(null);
let focused = $state(false);
const preview = new CommentPreview(() => draft.text);
const inset = $derived(variant === "framed" ? "field" : "card");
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
	class={["flex min-w-0 flex-col bg-bg", BOXES[variant]]}
	onfocusin={() => (focused = true)}
	{onfocusout}
>
	<div
		class={[
			"grid grid-cols-1 grid-rows-1 text-text-strong font-prose text-body leading-prose",
			open ? BODIES[variant] : null,
		]}
	>
		{#if preview.open}
			<section
				bind:this={previewPane}
				class={[
					"preview markdown-body col-start-1 row-start-1 overflow-y-auto wrap-anywhere",
					AREA_INSETS[inset],
				]}
				data-prose
				aria-label="Comment preview"
				tabindex="-1"
				{@attach externalLinks}
				{@attach proseTooltips(
					preview.html === null ? "" : markup(preview.html),
				)}
			>
				{#if draft.text.trim() === ""}
					<p class="text-text-subtle">Nothing to preview</p>
				{:else if preview.html !== null}
					{@html markup(preview.html)}
				{/if}
			</section>
		{/if}
		<div
			class="col-start-1 row-start-1 grid grid-cols-1 grid-rows-1"
			style:visibility={preview.open ? "hidden" : null}
		>
			<TextArea
				variant="bare"
				{inset}
				grows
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
.framed:has(:global(textarea:focus)) {
	box-shadow: var(--shadow-field-focus);
}

.body-growing {
	min-height: calc(20 * var(--u));
	max-height: calc(75 * var(--u));
}

.body-docked {
	min-height: calc(16 * var(--u));
	max-height: 20vh;
}

.preview {
	color: inherit;
	line-height: inherit;
}
</style>
