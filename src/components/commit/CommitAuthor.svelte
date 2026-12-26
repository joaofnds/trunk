<script lang="ts">
import ArrowDown from "@lucide/svelte/icons/arrow-down";
import ArrowUp from "@lucide/svelte/icons/arrow-up";
import { copySha, showCopyShaMenu } from "../../lib/clipboard.js";
import { exactDate } from "../../lib/exact-date.js";
import { dateTimeLabel } from "../../lib/relative-time.js";
import { shortOid } from "../../lib/short-oid.js";
import Chip, { type ChipTone } from "../../lib/ui/Chip.svelte";
import Avatar from "../Avatar.svelte";

interface Props {
	authorName: string;
	authorEmail: string;
	/** Seconds since the epoch, as git stores it. */
	authorTimestamp: number;
	parentOids: readonly string[];
	childOids: readonly string[];
	/** Null where there is no history to go to, and a relative's chip copies its SHA
	 *  there, as the chip of a commit does everywhere else. */
	onjump: ((oid: string) => void) | null;
}

const {
	authorName,
	authorEmail,
	authorTimestamp,
	parentOids,
	childOids,
	onjump,
}: Props = $props();

const authorDate = $derived(dateTimeLabel(authorTimestamp));

function press(oid: string) {
	if (onjump === null) void copySha(oid);
	else onjump(oid);
}

function tooltip(relation: "child" | "parent", oid: string): string {
	if (onjump === null) return "Copy SHA";

	return `Go to ${relation} ${shortOid(oid)} (right-click to copy SHA)`;
}
</script>

{#snippet relative(relation: "child" | "parent", oid: string, tone: ChipTone)}
	<Chip
		{tone}
		tooltip={tooltip(relation, oid)}
		onclick={() => press(oid)}
		oncontextmenu={(e) => showCopyShaMenu(e, oid)}
	>
		{#if relation === "child"}
			<ArrowUp size={12} />
		{:else}
			<ArrowDown size={12} />
		{/if}
		{shortOid(oid)}
	</Chip>
{/snippet}

<div
	class="border-b border-border px-3 py-2 text-small leading-normal text-text-muted"
>
	<div class="flex items-center gap-3">
		<Avatar name={authorName} size={22} />
		<div class="names flex-1 flex flex-col min-w-0">
			<span class="text-text-strong font-semibold">{authorName}</span>
			<span class="text-text-subtle">{authorEmail}</span>
			<span class="text-text-subtle" {...exactDate(authorTimestamp)}
				>{authorDate}</span
			>
		</div>
	</div>
	{#if parentOids.length > 0 || childOids.length > 0}
		<div class="mt-2 flex flex-col gap-1">
			{#if childOids.length > 0}
				<div class="flex items-center gap-2 flex-wrap">
					<span class="topo-lbl"
						>{childOids.length > 1 ? "Children" : "Child"}</span
					>
					{#each childOids as childOid (childOid)}
						{@render relative("child", childOid, "accent")}
					{/each}
				</div>
			{/if}
			{#if parentOids.length > 0}
				<div class="flex items-center gap-2 flex-wrap">
					<span class="topo-lbl"
						>{parentOids.length > 1 ? "Parents" : "Parent"}</span
					>
					{#each parentOids as parentOid, i (parentOid)}
						{@render relative(
							"parent",
							parentOid,
							i === 0 ? "accent" : "neutral",
						)}
					{/each}
				</div>
			{/if}
		</div>
	{/if}
</div>

<style>
.names > span {
	overflow: hidden;
	text-overflow: ellipsis;
	white-space: nowrap;
}

.topo-lbl {
	font-size: var(--text-small);
	color: var(--color-text-subtle);
	width: calc(31 * var(--u) / 2);
	flex-shrink: 0;
}
</style>
