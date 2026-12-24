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
	/** Empty when the commit is a tip, or when nav has not loaded. */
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
	<div class="identity">
		<Avatar name={authorName} size={22} />
		<div class="names">
			<span class="name">{authorName}</span>
			<span class="email">{authorEmail}</span>
			<span class="date" {...exactDate(authorTimestamp)}>{authorDate}</span>
		</div>
	</div>
	{#if parentOids.length > 0 || childOids.length > 0}
		<div class="topo">
			{#if childOids.length > 0}
				<div class="topo-row">
					<span class="topo-lbl"
						>{childOids.length > 1 ? "Children" : "Child"}</span
					>
					{#each childOids as childOid (childOid)}
						<Chip
							title="Go to child {childOid.slice(
								0,
								7,
							)} (right-click to copy SHA)"
							onclick={() => onjump?.(childOid)}
							oncontextmenu={(e) => showCopyShaMenu(e, childOid)}
							><ArrowUp size={12} />{shortOid(childOid)}</Chip
						>
					{/each}
				</div>
			{/if}
			{#if parentOids.length > 0}
				<div class="topo-row">
					<span class="topo-lbl"
						>{parentOids.length > 1 ? "Parents" : "Parent"}</span
					>
					{#each parentOids as parentOid, i (parentOid)}
						<Chip
							tone={i === 0 ? "accent" : "neutral"}
							title="Go to parent {parentOid.slice(
								0,
								7,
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
.identity {
	display: flex;
	align-items: center;
	gap: var(--space-3);
}
.names {
	flex: 1;
	display: flex;
	flex-direction: column;
	min-width: 0;
}
.names > span {
	overflow: hidden;
	text-overflow: ellipsis;
	white-space: nowrap;
}
.name {
	color: var(--color-text-strong);
	font-weight: var(--weight-semibold);
}
.email,
.date {
	color: var(--color-text-subtle);
	font-size: var(--text-small);
}

.topo {
	margin-top: var(--space-2);
	display: flex;
	flex-direction: column;
	gap: var(--space-1);
}
.topo-row {
	display: flex;
	align-items: center;
	gap: var(--space-2);
	flex-wrap: wrap;
}
.topo-lbl {
	font-size: var(--text-small);
	color: var(--color-text-subtle);
	width: calc(31 * var(--u) / 2);
	flex-shrink: 0;
}
</style>
