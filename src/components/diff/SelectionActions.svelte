<script lang="ts" module>
import type { TextRange } from "../../lib/character-history.js";
import { CONTROL_SM_HEIGHT } from "../../lib/chrome-heights.js";
import type { LineSide } from "../../lib/shown-file.js";
import type { DiffLine, FileDiff } from "../../lib/types.js";

/** What presses for the history of these lines of a file, or null where the
 *  diff lists no history. */
export type LinesHistory = (
	file: FileDiff,
	lines: readonly DiffLine[],
) => (() => void) | null;

/** What follows the characters of a line, shown on one side, that `range`
 *  covers back through the edits that wrote them, or null where the diff
 *  follows no history. */
export type CharactersHistory = (
	file: FileDiff,
	line: DiffLine,
	side: LineSide,
	range: TextRange,
) => (() => void) | null;

/** The line the selection's actions sit on, which of them the selection
 *  takes, and whether the press that is making the selection is still held. */
export interface SelectionActionsPlace {
	hunkKey: string;
	lineIndex: number;
	/** The lines a comment on the selection covers, or null where the
	 *  selection takes no comment. */
	commentCount: number | null;
	/** Presses for the selected lines' history, or null where the diff lists
	 *  none. */
	history: (() => void) | null;
	/** The press that is making the selection is still held. */
	held: boolean;
}

/** The space a diff keeps after its last line for the part of the button that
 *  hangs below it. */
export const SELECTION_ACTIONS_CLEARANCE = CONTROL_SM_HEIGHT;
</script>

<script lang="ts">
// The actions on the selected lines, on the bottom edge of the selection's last
// line: a comment on them, and the list of commits that changed them. On a line
// whose code holds the text selection, the history of the characters selected
// joins them, and pressing it leaves that selection in place to copy. It holds
// no width in the line, so the line's code wraps and measures as it would
// without it, and it stays inside the viewport's right edge while a wide line
// pans.
import History from "@lucide/svelte/icons/history";
import MessageSquareText from "@lucide/svelte/icons/message-square-text";
import SquareDashedText from "@lucide/svelte/icons/square-dashed-text";
import Button from "../../lib/ui/Button.svelte";
import ButtonGroup from "../../lib/ui/ButtonGroup.svelte";

interface Props {
	/** The lines a comment on the selection covers, or null where the
	 *  selection takes no comment. */
	commentCount: number | null;
	oncomment: () => void;
	/** Presses for the selected lines' history, or null where the diff lists
	 *  none. */
	history: (() => void) | null;
	/** Follows the characters selected in the line's code, or null where the
	 *  line holds no text selection whose history the diff follows. */
	oncharacters?: (() => void) | null;
	/** The press that is making the selection is still held. */
	held: boolean;
	safeEnd?: boolean;
}

let {
	commentCount,
	oncomment,
	history,
	oncharacters = null,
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

{#snippet charactersLabel()}
	<span class="inline-flex items-center gap-2">
		<SquareDashedText size={14} aria-hidden="true" />
		Character history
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
						Comment on {commentCount} {commentCount === 1 ? "line" : "lines"}
					</span>
				</Button>
			{/if}
			{#if history !== null}
				<Button joined onclick={history}>{@render linesLabel()}</Button>
			{/if}
			{#if oncharacters}
				<Button
					joined
					onmousedown={(e: MouseEvent) => e.preventDefault()}
					onclick={oncharacters}
				>
					{@render charactersLabel()}
				</Button>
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
/* Straddles the line's bottom edge, at its right, where it covers the end of
   a line rather than its code. It appears at once, since it shows on every
   selection and a fade would only slow the hand. */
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

/* The old side of a split diff can run out of room on the leading edge.
   Keep the whole button reachable by aligning it to the start in that case. */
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
