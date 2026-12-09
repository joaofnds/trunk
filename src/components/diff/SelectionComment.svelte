<script lang="ts" module>
import { CONTROL_SM_HEIGHT } from "../../lib/chrome-heights.js";

/** The line the selection's Comment action sits on. */
export interface SelectionCommentPlace {
	hunkKey: string;
	lineIndex: number;
	count: number;
}

/** The space a diff keeps after its last line for the part of the button that
 *  hangs below it. */
export const SELECTION_COMMENT_CLEARANCE = CONTROL_SM_HEIGHT;
</script>

<script lang="ts">
// The one control that starts a comment on the selected lines, on the bottom
// edge of the selection's last line. It holds no width in the line, so the
// line's code wraps and measures as it would without it, and it stays inside
// the viewport's right edge while a wide line pans.
import MessageSquareText from "@lucide/svelte/icons/message-square-text";
import Button from "../../lib/ui/Button.svelte";

interface Props {
	oncomment: () => void;
	count: number;
	safeEnd?: boolean;
}

let { oncomment, count, safeEnd = false }: Props = $props();
</script>

<div class="selection-comment-track" class:safe-end={safeEnd}>
	<div class="selection-comment rounded bg-surface-raised">
		<Button size="md" aria-keyshortcuts="C" onclick={oncomment}>
			<span class="inline-flex items-center gap-2 font-medium text-text-strong">
				<MessageSquareText size={14} class="text-accent" aria-hidden="true" />
				Comment on {count} {count === 1 ? "line" : "lines"}
			</span>
		</Button>
	</div>
</div>

<style>
/* Sticky against the scrollport's right edge, so a line wider than the view
   keeps its action in reach; with no width and no height it changes nothing
   the row model measured. */
.selection-comment-track {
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
.selection-comment {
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
.safe-end .selection-comment {
	position: static;
	flex: none;
	align-self: flex-end;
}
</style>
