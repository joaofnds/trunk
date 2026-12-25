<script lang="ts" module>
import { CONTROL_SM_HEIGHT } from "../../lib/chrome-heights.js";
import type { DiffLine, FileDiff } from "../../lib/command-replies.js";
import { plural } from "../../lib/plural.js";

export type LinesHistory = (
	file: FileDiff,
	lines: readonly DiffLine[],
) => (() => void) | null;

export const SELECTION_ACTIONS_CLEARANCE = CONTROL_SM_HEIGHT;
</script>

<script lang="ts">
import History from "@lucide/svelte/icons/history";
import MessageSquareText from "@lucide/svelte/icons/message-square-text";
import Button from "../../lib/ui/Button.svelte";
import ButtonGroup from "../../lib/ui/ButtonGroup.svelte";

interface Props {
	/** The lines a comment on the selection covers, or null where the
	 *  selection takes no comment. */
	commentCount: number | null;
	oncomment: () => void;
	history: (() => void) | null;
	held: boolean;
	safeEnd?: boolean;
}

let {
	commentCount,
	oncomment,
	history,
	held,
	safeEnd = false,
}: Props = $props();
</script>

{#snippet linesLabel()}
	<span class="inline-flex items-center gap-2">
		<History size={14} aria-hidden="true" />
		Line history
	</span>
{/snippet}

<div class="selection-actions-track" class:safe-end={safeEnd}>
	<div class="selection-actions rounded bg-surface-raised" class:held>
		<ButtonGroup>
			{#if commentCount !== null}
				<Button joined aria-keyshortcuts="C" onclick={oncomment}>
					<span
						class="inline-flex items-center gap-2 font-medium text-text-strong"
					>
						<MessageSquareText
							size={14}
							class="text-accent"
							aria-hidden="true"
						/>
						Comment on {plural(commentCount, "line")}
					</span>
				</Button>
			{/if}
			{#if history !== null}
				<Button joined onclick={history}>{@render linesLabel()}</Button>
			{/if}
		</ButtonGroup>
	</div>
</div>

<style>
/* Sticky against the scrollport's right edge, so a line wider than the view
   keeps its action in reach; with no width and no height it changes nothing
   the row model measured. */
.selection-actions-track {
	position: sticky;
	right: var(--space-4);
	align-self: flex-end;
	width: 0;
	height: 0;
	margin-left: auto;
}
.selection-actions {
	position: absolute;
	right: 0;
	bottom: 0;
	transform: translateY(50%);
	display: inline-flex;
	font-family: var(--font-sans);
	white-space: nowrap;
	user-select: none;
}

.safe-end {
	position: static;
	display: flex;
	justify-content: safe flex-end;
	width: 100%;
}
.safe-end .selection-actions {
	position: static;
	flex: none;
	align-self: flex-end;
}

/* The action shows from the press that starts a range, and it hangs over the
   line below the range's last one. While that press is held, the pointer
   passes through it to the line under it, so the drag can still reach that
   line. */
.selection-actions.held {
	pointer-events: none;
}
</style>
