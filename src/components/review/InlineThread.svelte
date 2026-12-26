<script module lang="ts">
/** What joins a card to the lines of its range: the range's edge drawn on down
 *  beside it, or a border of its own where another range has the edge. */
export type RangeAttachment = "edge" | "active-edge" | "border";

const ATTACHED_FRAME: Readonly<Record<RangeAttachment, string>> = {
	// A start border beside the edge would notch it where the borders meet.
	edge: "rounded-e border-y border-e",
	"active-edge": "rounded-e border-y border-e",
	border: "rounded rounded-ss-none border border-s-2",
};
</script>

<script lang="ts">
import type { Thread } from "../../lib/command-replies.js";
import type { ThreadEditorSession } from "../../lib/review/review-editors.svelte.js";
import type { ThreadFolds } from "../../lib/review/thread-folds.svelte.js";
import { diffLabel } from "../../lib/review/thread-labels.js";
import StatePill from "./StatePill.svelte";
import ThreadCard from "./ThreadCard.svelte";
import ThreadLines from "./ThreadLines.svelte";

interface Props {
	thread: Thread;
	repoPath: string;
	editor: ThreadEditorSession;
	folds: ThreadFolds;
	virtualized: boolean;
	split: boolean;
	attachment?: RangeAttachment | undefined;
}

const {
	thread,
	repoPath,
	editor,
	folds,
	virtualized,
	split,
	attachment,
}: Props = $props();

const rangeLabel = $derived(attachment ? diffLabel(thread, { split }) : null);
</script>

<ThreadCard
	{thread}
	{repoPath}
	{editor}
	{folds}
	searchQuery=""
	{virtualized}
	confirmDelete={false}
	keysActOn="none"
	ranged={rangeLabel !== null}
	class={["w-full", attachment ? ATTACHED_FRAME[attachment] : "rounded border"]}
	aria-label={rangeLabel}
>
	{#snippet heading()}
		{#if rangeLabel !== null}
			<span
				class={[
					"shrink-0 text-small",
					attachment === "active-edge"
						? "font-semibold text-info"
						: "font-medium text-text-strong",
				]}
				>{rangeLabel}</span
			>
		{/if}
		<StatePill state={thread.state} />
		{#if rangeLabel === null}
			<ThreadLines {thread} {split} />
		{/if}
		{#if thread.stale}
			<StatePill state="stale" />
		{/if}
	{/snippet}
</ThreadCard>
