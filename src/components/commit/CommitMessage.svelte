<script lang="ts">
import ChevronDown from "@lucide/svelte/icons/chevron-down";
import ChevronUp from "@lucide/svelte/icons/chevron-up";
import {
	BODY_CLAMP_LINES,
	bodyOverflows,
} from "../../lib/commit-body-clamp.js";
import type { MessageMatch } from "../../lib/commit-message-find.js";
import { findScope } from "../../lib/find-scope.js";
import Button from "../../lib/ui/Button.svelte";

interface Props {
	summary: string;
	body: string | null;
	/** Read by the clamp below, so selecting another commit re-clamps. */
	oid: string;
	match: MessageMatch | undefined;
	onfind: () => void;
	onclosefind: () => boolean;
}

let { summary, body, oid, match, onfind, onclosefind }: Props = $props();
let region: HTMLElement;
export function focusMessage() {
	region.focus({ preventScroll: true });
}

// The prose is selectable; taking focus on the initial press leaves the
// browser's default drag and double-click selection gestures intact.
function focusProse(event: PointerEvent) {
	if (
		event.target instanceof Element &&
		event.target.closest("[data-prose-block]")
	) {
		focusMessage();
	}
}

$effect(() => {
	if (match) {
		region
			.querySelector("mark")
			?.scrollIntoView({ block: "nearest", inline: "nearest" });
	}
});

// A long body used to push the file list past the bottom of the panel, since
// the body, the notes and the file list share one scroller. The body is clamped
// to a fixed number of lines and the reader opens it when they want it.
//
// Expansion belongs to the reading rather than to the commit. Reading the OID
// below resets the expansion with it, so moving away clamps again, and so does
// coming back to a commit expanded earlier. Remembering it per commit instead
// put the file list back below the fold on a second visit.
let bodyExpanded = $derived.by(() => {
	void oid;
	return false;
});
let renderedLines = $state<number>();
function measureBody(node: HTMLElement) {
	const observer = new ResizeObserver(([entry]) => {
		const lineHeight = Number.parseFloat(getComputedStyle(node).lineHeight);
		if (lineHeight > 0 && entry.contentRect.height > 0) {
			renderedLines = Math.round(entry.contentRect.height / lineHeight);
		}
	});
	observer.observe(node);
	return {
		destroy: () => {
			observer.disconnect();
			renderedLines = undefined;
		},
	};
}
let bodyExpandable = $derived(bodyOverflows(body, renderedLines));
let bodyClamped = $derived(
	bodyExpandable && !bodyExpanded && match?.part !== "body",
);
</script>

{#snippet passage(text: string, part: MessageMatch["part"])}
	{#if match?.part === part}
		{text.slice(0, match.start)}<mark class="find-match"
			>{text.slice(match.start, match.end)}</mark
		>{text.slice(match.end)}
	{:else}
		{text}
	{/if}
{/snippet}

<section
	aria-label="Commit message"
	tabindex="-1"
	onpointerdown={focusProse}
	bind:this={region}
	{@attach findScope(onfind, onclosefind)}
	class="commit-message"
	data-prose-selection
>
	<div class="select-text summary" class:has-body={body} data-prose-block>
		{@render passage(summary, "summary")}
	</div>
	{#if body}
		<div
			class="commit-body"
			class:clamped={bodyClamped}
			data-testid="commit-body"
			data-clamped={bodyClamped}
			style:--body-clamp-lines={BODY_CLAMP_LINES}
		>
			<div class="select-text" data-prose-block use:measureBody
				>{@render passage(body, "body")}</div
			>
		</div>
		{#if bodyExpandable && match?.part !== "body"}
			<div class="mt-1">
				<Button
					variant="ghost"
					size="sm"
					aria-expanded={!bodyClamped}
					onclick={() => {
						bodyExpanded = !bodyExpanded;
					}}
				>
					{#if bodyClamped}
						<ChevronDown size={12} />
					{:else}
						<ChevronUp size={12} />
					{/if}
					<span>{bodyClamped ? "Show more" : "Show less"}</span>
				</Button>
			</div>
		{/if}
	{/if}
</section>

<style>
.commit-message {
	padding: var(--space-3);
	border-bottom: 1px solid var(--color-border);
}
.summary {
	font-family: var(--font-prose);
	font-size: var(--text-body);
	font-weight: var(--weight-semibold);
	color: var(--color-text);
	line-height: var(--leading-normal);
}
.summary.has-body {
	margin-bottom: var(--space-2);
}

/* Commit body. Clamped to a line count rather than given its own scrollbar:
     an inline scroll area inside the panel's own scroller is content readers
     skip past, and it would leave the file list just as far down. */
.commit-body {
	font-family: var(--font-prose);
	font-size: var(--text-callout);
	color: var(--color-text-muted);
	line-height: var(--leading-normal);
	margin-top: var(--space-2);
	/* Bodies arrive hard-wrapped at the author's terminal width, and some carry
       indented code or lists, so the newlines and the leading spaces are both
       content: `pre-wrap` rather than `pre-line`. The cost is that a line longer
       than this pane wraps a second time and leaves a short remainder under it.
       Narrowing the type and opening the leading keeps that remainder rare at
       the widths this panel is actually used at. */
	white-space: pre-wrap;
	overflow-wrap: break-word;
}
.commit-body.clamped {
	max-height: calc(
		var(--body-clamp-lines) *
		var(--leading-normal) *
		var(--text-callout)
	);
	overflow: hidden;
	/* Fade the cut so the clamp reads as text continuing rather than as a
       paragraph that happens to end mid-sentence. */
	mask-image: linear-gradient(to bottom, black calc(100% - 1.6em), transparent);
}
</style>
