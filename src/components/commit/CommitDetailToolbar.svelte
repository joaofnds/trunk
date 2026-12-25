<script lang="ts">
import ChevronDown from "@lucide/svelte/icons/chevron-down";
import ChevronUp from "@lucide/svelte/icons/chevron-up";
import X from "@lucide/svelte/icons/x";
import type { Snippet } from "svelte";
import { copySha } from "../../lib/clipboard.js";
import { focusInEditable, keyChord, keyInDialog } from "../../lib/keyboard.js";
import type { CommitPager } from "../../lib/repo/commit-pager.js";
import Badge from "../../lib/ui/Badge.svelte";
import Button from "../../lib/ui/Button.svelte";

interface Props {
	oid: string;
	shortOid: string;
	onclose: () => void;
	/** Where the commit the pane shows stands in the graph, for the readout. */
	pager: CommitPager | null;
	/** Where the chevrons and the keys step from. */
	stepFrom: CommitPager | null;
	onnavigate: ((oid: string) => void) | undefined;
	/** False while the review panel holds the center, whose J and K move between threads. */
	pagerKeys: boolean;
	/** Controls drawn between the SHA and the pager. */
	children?: Snippet;
}

let {
	oid,
	shortOid,
	onclose,
	pager,
	stepFrom,
	onnavigate,
	pagerKeys,
	children,
}: Props = $props();

const newerOid = $derived(stepFrom?.newerOid ?? null);
const olderOid = $derived(stepFrom?.olderOid ?? null);

function goTo(target: string | null) {
	if (target !== null) onnavigate?.(target);
}

// j/k step older/newer through the same navigate path as the pager, so review
// flows without focusing the graph. Vim-style: j = down = older, k = up = newer.
// Arrow keys are left to CommitGraph's own (container-scoped) handler.
function handlePaneKeydown(e: KeyboardEvent) {
	if (!pagerKeys) return;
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
		<Badge title="Copy SHA" onclick={() => copySha(oid)}>{shortOid}</Badge>
	</span>
	{@render children?.()}

	{#if pager}
		<span class="pager">
			<Button
				icon
				size="sm"
				variant="ghost"
				aria-label="Go to newer commit"
				title="Newer commit"
				disabled={newerOid === null}
				onclick={() => goTo(newerOid)}
				><ChevronUp size={14} /></Button
			>
			<span class="pager-pos"
				>{`${pager.index} / ${pager.total}${pager.hasMore ? "+" : ""}`}</span
			>
			<Button
				icon
				size="sm"
				variant="ghost"
				aria-label="Go to older commit"
				title="Older commit"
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

<style>
/* The pager steps to the newer or older adjacent commit in graph order. */
.pager {
	display: inline-flex;
	align-items: center;
	flex-shrink: 0;
}
.pager-pos {
	font-size: var(--text-caption);
	color: var(--color-text-subtle);
	font-variant-numeric: tabular-nums;
}
</style>
