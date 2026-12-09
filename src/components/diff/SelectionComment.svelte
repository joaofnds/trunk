<script lang="ts" module>
import { CONTROL_SM_HEIGHT } from "../../lib/chrome-heights.js";

/** The line the selection's Comment action sits on. */
export interface SelectionCommentPlace {
	hunkKey: string;
	lineIndex: number;
}

/** The space a diff keeps after its last line so the action shows whole there:
 *  a small control's height holds the half of it that hangs below the line. */
export const SELECTION_COMMENT_CLEARANCE = CONTROL_SM_HEIGHT;
</script>

<script lang="ts">
// The one control that starts a comment on the selected lines, on the bottom
// edge of the selection's last line. It holds no width in the line, so the
// line's code wraps and measures as it would without it, and it stays inside
// the viewport's right edge while a wide line pans.
import Keycap from "../../lib/ui/Keycap.svelte";
import Popover from "../../lib/ui/Popover.svelte";
import DiffActionButton from "./DiffActionButton.svelte";
import DiffActionGroup from "./DiffActionGroup.svelte";

interface Props {
	oncomment: () => void;
	count: number;
}

let { oncomment, count }: Props = $props();
</script>

<div class="selection-comment-track">
	<div class="selection-comment">
		<Popover variant="bar">
			<div class="flex px-1">
				<DiffActionGroup label={`${count} ${count === 1 ? "line" : "lines"}`}>
					<DiffActionButton
						action="comment"
						label="Comment on selected lines"
						compactHeader={false}
						keyShortcut="C"
						onclick={oncomment}
					/>
					<Keycap>C</Keycap>
				</DiffActionGroup>
			</div>
		</Popover>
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
</style>
