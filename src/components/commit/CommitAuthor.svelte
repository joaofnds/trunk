<script lang="ts">
import ArrowDown from "@lucide/svelte/icons/arrow-down";
import ArrowUp from "@lucide/svelte/icons/arrow-up";
import { showCopyShaMenu } from "../../lib/clipboard.js";
import { exactDate } from "../../lib/exact-date.js";
import { dateTimeLabel } from "../../lib/relative-time.js";
import { shortOid } from "../../lib/short-oid.js";
import Chip from "../../lib/ui/Chip.svelte";
import Avatar from "../Avatar.svelte";

interface Props {
	authorName: string;
	authorEmail: string;
	/** Seconds since the epoch, as git stores it. */
	authorTimestamp: number;
	parentOids: readonly string[];
	childOids: readonly string[];
	onjump: ((oid: string) => void) | undefined;
}

let {
	authorName,
	authorEmail,
	authorTimestamp,
	parentOids,
	childOids,
	onjump,
}: Props = $props();

let authorDate = $derived(dateTimeLabel(authorTimestamp));
</script>

<div class="commit-author">
	<div class="flex items-center gap-3">
		<Avatar name={authorName} size={22} />
		<div class="names flex-1 flex flex-col min-w-0">
			<span class="text-text-strong font-semibold">{authorName}</span>
			<span class="email">{authorEmail}</span>
			<span class="date" {...exactDate(authorTimestamp)}>{authorDate}</span>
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
						<Chip
							tooltip="Go to child {shortOid(
								childOid,
							)} (right-click to copy SHA)"
							onclick={() => onjump?.(childOid)}
							oncontextmenu={(e) => showCopyShaMenu(e, childOid)}
							><ArrowUp size={12} />{shortOid(childOid)}</Chip
						>
					{/each}
				</div>
			{/if}
			{#if parentOids.length > 0}
				<div class="flex items-center gap-2 flex-wrap">
					<span class="topo-lbl"
						>{parentOids.length > 1 ? "Parents" : "Parent"}</span
					>
					{#each parentOids as parentOid, i (parentOid)}
						<Chip
							tone={i === 0 ? "accent" : "neutral"}
							tooltip="Go to parent {shortOid(
								parentOid,
							)} (right-click to copy SHA)"
							onclick={() => onjump?.(parentOid)}
							oncontextmenu={(e) => showCopyShaMenu(e, parentOid)}
							><ArrowDown size={12} />{shortOid(parentOid)}</Chip
						>
					{/each}
				</div>
			{/if}
		</div>
	{/if}
</div>

<style>
.commit-author {
	padding: var(--space-2) var(--space-3);
	border-bottom: 1px solid var(--color-border);
	font-size: var(--text-small);
	color: var(--color-text-muted);
}
.names > span {
	overflow: hidden;
	text-overflow: ellipsis;
	white-space: nowrap;
}
.email,
.date {
	color: var(--color-text-subtle);
	font-size: var(--text-small);
}

.topo-lbl {
	font-size: var(--text-small);
	color: var(--color-text-subtle);
	width: calc(31 * var(--u) / 2);
	flex-shrink: 0;
}
</style>
