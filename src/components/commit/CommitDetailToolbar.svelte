<script lang="ts">
import ChevronDown from "@lucide/svelte/icons/chevron-down";
import ChevronUp from "@lucide/svelte/icons/chevron-up";
import X from "@lucide/svelte/icons/x";
import type { Snippet } from "svelte";
import { copySha } from "../../lib/clipboard.js";
import { focusInEditable, keyChord, keyInDialog } from "../../lib/keyboard.js";
import type { CommitSteps } from "../../lib/repo/commit-pager.js";
import Badge from "../../lib/ui/Badge.svelte";
import Button from "../../lib/ui/Button.svelte";

interface Props {
	oid: string;
	shortOid: string;
	onclose: () => void;
	/** Null where the commit is shown apart from the history. */
	steps: CommitSteps | null;
	children?: Snippet;
}

const { oid, shortOid, onclose, steps, children }: Props = $props();

const place = $derived(steps?.shown ?? null);
const newerOid = $derived(steps?.from?.newerOid ?? null);
const olderOid = $derived(steps?.from?.olderOid ?? null);

function goTo(target: string | null) {
	if (target !== null) steps?.goTo(target);
}

// j/k step older/newer through the same navigate path as the pager, so review
// flows without focusing the graph. Vim-style: j = down = older, k = up = newer.
// Arrow keys are left to CommitGraph's own (container-scoped) handler.
function handlePaneKeydown(e: KeyboardEvent) {
	if (!steps?.keys) return;

	const chord = keyChord(e);
	if (chord !== "j" && chord !== "k") return;

	if (
		e.defaultPrevented ||
		keyInDialog(e) ||
		focusInEditable(document.activeElement)
	) {
		return;
	}

	const target = chord === "j" ? olderOid : newerOid;
	if (target === null) return;

	e.preventDefault();
	goTo(target);
}
</script>

<svelte:window onkeydown={handlePaneKeydown} />

<div
	class="min-h-bar shadow-hairline py-1 px-1 flex flex-wrap items-center gap-1 shrink-0"
>
	<span class="flex-1 flex items-center">
		<Badge tooltip="Copy SHA" onclick={() => copySha(oid)}>{shortOid}</Badge>
	</span>
	{@render children?.()}

	{#if place}
		<span class="inline-flex items-center shrink-0">
			<Button
				icon
				size="sm"
				variant="ghost"
				aria-label="Go to newer commit"
				tooltip="Newer commit"
				disabled={newerOid === null}
				onclick={() => goTo(newerOid)}
				><ChevronUp size={14} /></Button
			>
			<span class="text-caption text-text-subtle tabular-nums"
				>{`${place.index} / ${place.total}${place.hasMore ? "+" : ""}`}</span
			>
			<Button
				icon
				size="sm"
				variant="ghost"
				aria-label="Go to older commit"
				tooltip="Older commit"
				disabled={olderOid === null}
				onclick={() => goTo(olderOid)}
				><ChevronDown size={14} /></Button
			>
		</span>
	{/if}
	<Button
		icon
		size="sm"
		variant="ghost"
		aria-label="Close commit detail"
		onclick={onclose}
		><X size={14} /></Button
	>
</div>
