<script lang="ts">
import ChevronDown from "@lucide/svelte/icons/chevron-down";
import ChevronUp from "@lucide/svelte/icons/chevron-up";
import {
	BODY_CLAMP_LINES,
	bodyOverflows,
} from "../../lib/commit/commit-body-clamp.js";
import type { MessageMatch } from "../../lib/commit/commit-message-find.js";
import { findScope } from "../../lib/find-scope.js";
import { lastItem } from "../../lib/item-at.js";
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

const { summary, body, oid, match, onfind, onclosefind }: Props = $props();
let region: HTMLElement;
export function focusMessage() {
	region.focus({ preventScroll: true });
}

export function revealMatch() {
	region
		.querySelector("mark")
		?.scrollIntoView({ block: "nearest", inline: "nearest" });
}

// The prose is selectable; taking focus on the initial press leaves the
// browser's default drag and double-click selection gestures intact.
function focusProse(event: PointerEvent) {
	if (event.target instanceof Element && event.target.closest("[data-prose]")) {
		focusMessage();
	}
}

// The body, the notes and the file list share one scroller, so a long body opened here
// pushes the files out of sight. Reading the OID clamps it again on every move to a commit,
// one expanded earlier included.
let bodyExpanded = $derived.by(() => {
	void oid;
	return false;
});
let renderedLines = $state<number>();
function measureBody(node: HTMLElement) {
	const observer = new ResizeObserver((entries) => {
		const height = lastItem(entries).contentRect.height;
		const lineHeight = Number.parseFloat(getComputedStyle(node).lineHeight);
		if (lineHeight > 0 && height > 0) {
			renderedLines = Math.round(height / lineHeight);
		}
	});
	observer.observe(node);

	return () => {
		observer.disconnect();
		renderedLines = undefined;
	};
}
const bodyExpandable = $derived(bodyOverflows(body, renderedLines));
const bodyClamped = $derived(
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
	class="p-3 border-b border-border"
>
	<div
		class="summary font-prose text-body font-semibold text-text leading-normal"
		class:has-body={body}
		data-testid="commit-summary"
		data-prose
	>
		{@render passage(summary, "summary")}
	</div>
	{#if body}
		<!--
			`pre-wrap` rather than `pre-line`: bodies arrive hard-wrapped, and some carry
			indented code or lists, so the leading spaces are content too.
		-->
		<div
			class="commit-body mt-2 font-prose text-callout leading-normal wrap-break-word whitespace-pre-wrap text-text-muted"
			class:clamped={bodyClamped}
			data-testid="commit-body"
			data-clamped={bodyClamped}
			style:--body-clamp-lines={BODY_CLAMP_LINES}
		>
			<div data-prose {@attach measureBody}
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
.summary.has-body {
	margin-bottom: var(--space-2);
}

/* Clamped to a line count rather than given its own scrollbar: an inline scroll
   area inside the panel's own scroller is content readers skip past, and it
   would leave the file list just as far down. */
.commit-body.clamped {
	max-height: calc(
		var(--body-clamp-lines) *
		var(--leading-normal) *
		var(--text-callout)
	);
	overflow: hidden;
	mask-image: linear-gradient(to bottom, black calc(100% - 1.6em), transparent);
}
</style>
