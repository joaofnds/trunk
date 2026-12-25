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
import FoundText from "./FoundText.svelte";
import RebaseActionButton from "./RebaseActionButton.svelte";

interface Props {
	commit: PlannedCommit;
	/** The message it ends up with, as a row says it. */
	message: string;
	index: number;
	columns: RebaseColumns;
	/** Whether the cursor is on it. */
	current: boolean;
	/** Whether git is running the plan, which holds it as it is. */
	held: boolean;
	/** What the search found of it, when it is the match on show. */
	match: PlanMatch | undefined;
	/** The id of the text that says why git could not take it. */
	problemId: string | undefined;
	onselect: () => void;
	/** Opens its message to edit. */
	onedit: () => void;
	onact: (action: RebaseAction) => void;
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
	class="rebase-row"
	class:h-row={!match}
	class:rebase-row-focused={current}
	class:rebase-row-match={match !== undefined}
	class:rebase-row-drop={dropped}
	class:pl-4={squashed}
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
		<RebaseActionButton {commit} disabled={held} onchoose={onact} />
	</div>
	<div
		class="rebase-cell-message truncate"
		style:padding="0 {COLUMN_PADDING_X}px"
	>
		{#if match?.field === "message"}
			<span class="block overflow-hidden" class:line-through={dropped}
				><FoundText text={message} {match} /></span
			>
		{:else}
			<span class:line-through={dropped}>{message}</span>
		{/if}
	</div>
	{#if columns.shows("sha")}
		<div class="truncate" style:padding="0 {COLUMN_PADDING_X}px">
			<LinkButton
				mono
				truncate
				title="Copy SHA"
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
		<div class="truncate" style:padding="0 {COLUMN_PADDING_X}px">
			<span class:line-through={dropped}>{commit.authorName}</span>
		</div>
	{/if}
	{#if columns.shows("date")}
		<div
			class="truncate text-text-muted"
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
.rebase-row {
	position: relative;
	display: grid;
	align-items: center;
	font-size: var(--text-body);
	color: var(--color-text);
	cursor: grab;
}

.rebase-row:hover:not(.rebase-row-focused) {
	background: var(--color-surface);
}

.rebase-row-focused {
	background: var(--color-selected-row);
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
	left: calc(3 * var(--u) / 4);
	top: 50%;
	display: flex;
	transform: translateY(-50%);
	color: var(--color-accent-alt);
	z-index: 1;
	pointer-events: none;
}
</style>
