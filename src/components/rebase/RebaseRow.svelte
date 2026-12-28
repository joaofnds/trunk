<script lang="ts">
import ArrowDown from "@lucide/svelte/icons/arrow-down";
import { copySha } from "../../lib/clipboard.js";
import type { RebaseAction } from "../../lib/command-arguments.js";
import { exactDate } from "../../lib/exact-date.js";
import { COLUMN_PADDING_X } from "../../lib/graph/graph-constants.js";
import { getMinuteClock } from "../../lib/minute-clock.svelte.js";
import type { RebaseColumns } from "../../lib/rebase/rebase-columns.svelte.js";
import type { PlanMatch } from "../../lib/rebase/rebase-find.js";
import type { PlannedCommit } from "../../lib/rebase/rebase-plan.svelte.js";
import { relativeLabel } from "../../lib/relative-time.js";
import LinkButton from "../../lib/ui/LinkButton.svelte";
import ConventionalSummary from "../ConventionalSummary.svelte";
import FoundText from "./FoundText.svelte";
import RebaseActionButton from "./RebaseActionButton.svelte";

interface Props {
	commit: PlannedCommit;
	message: string;
	index: number;
	columns: RebaseColumns;
	current: boolean;
	held: boolean;
	match: PlanMatch | undefined;
	problemId: string | undefined;
	onselect: () => void;
	onedit: () => void;
	onact: (action: RebaseAction) => void;
	canmove: (direction: 1 | -1) => boolean;
	onmove: (direction: 1 | -1) => void;
}

const {
	commit,
	message,
	index,
	columns,
	current,
	held,
	match,
	problemId,
	onselect,
	onedit,
	onact,
	canmove,
	onmove,
}: Props = $props();

const clock = getMinuteClock();

const dropped = $derived(commit.action === "drop");
const squashed = $derived(commit.action === "squash");

function press(event: KeyboardEvent) {
	if (event.target !== event.currentTarget) return;

	if (event.key === "Enter") onedit();
	else if (event.key === " ") onselect();
	else return;

	event.preventDefault();
}
</script>

<div
	class={[
		"rebase-row relative grid cursor-grab items-center text-body leading-normal text-text focus-visible:outline-hidden",
		squashed ? "pl-5 pr-1" : "px-1",
	]}
	class:h-row={!match}
	class:bg-selected-row={current}
	class:rebase-row-match={match !== undefined}
	class:rebase-row-drop={dropped}
	role="option"
	aria-selected={current}
	aria-describedby={problemId}
	tabindex="0"
	data-rebase-row={index}
	style:grid-template-columns={columns.tracks}
	onclick={onselect}
	onkeydown={press}
	ondblclick={onedit}
>
	{#if squashed}
		<span class="squash-arrow"><ArrowDown size={12} /></span>
	{/if}
	<div
		class="flex min-h-row shrink-0 items-center gap-1"
		style:padding="0 {COLUMN_PADDING_X}px"
	>
		<RebaseActionButton
			{commit}
			disabled={held}
			onchoose={onact}
			{canmove}
			{onmove}
		/>
	</div>
	<div
		class="truncate"
		data-testid="rebase-message"
		style:padding="0 {COLUMN_PADDING_X}px"
	>
		{#if match?.field === "message"}
			<span class="block overflow-hidden" class:line-through={dropped}
				><FoundText text={message} {match} /></span
			>
		{:else}
			<span class:line-through={dropped}
				><ConventionalSummary summary={message} /></span
			>
		{/if}
	</div>
	{#if columns.shows("sha")}
		<div class="truncate text-small" style:padding="0 {COLUMN_PADDING_X}px">
			<LinkButton
				mono
				truncate
				tone="muted"
				tooltip="Copy SHA"
				onclick={(event) => {
					event.stopPropagation();
					copySha(commit.oid);
				}}
				onkeydown={(event) => event.stopPropagation()}
				ondblclick={(event) => event.stopPropagation()}
				>{commit.shortOid}</LinkButton
			>
		</div>
	{/if}
	{#if columns.shows("author")}
		<div
			class="truncate text-callout text-text-muted"
			style:padding="0 {COLUMN_PADDING_X}px"
		>
			<span class:line-through={dropped}>{commit.authorName}</span>
		</div>
	{/if}
	{#if columns.shows("date")}
		<div
			class="truncate text-small text-text-muted"
			style:padding="0 {COLUMN_PADDING_X}px"
		>
			<span class:line-through={dropped} {...exactDate(commit.authorTimestamp)}
				>{relativeLabel(commit.authorTimestamp, {
					nowMinute: clock.minute,
				})}</span
			>
		</div>
	{/if}
	{#if match?.field === "sha"}
		<div
			class="col-span-full min-w-0 px-2 pb-1 break-all text-small font-mono text-text-muted"
		>
			SHA
			<FoundText text={commit.oid} {match} />
		</div>
	{/if}
</div>

<style>
.rebase-row:hover:not([aria-selected="true"]) {
	background: var(--color-hover);
}

.rebase-row-match {
	outline: 2px solid var(--color-accent);
	outline-offset: -2px;
	background: var(--color-search-current);
}

.rebase-row-drop {
	opacity: var(--opacity-dimmed);
}

.squash-arrow {
	position: absolute;
	left: calc(7 * var(--u) / 4);
	top: 50%;
	display: flex;
	transform: translateY(-50%);
	color: var(--color-accent-alt);
	z-index: 1;
	pointer-events: none;
}
</style>
