<script lang="ts">
import { untrack } from "svelte";
import {
	type DiffLayoutProps,
	InlineDiff,
} from "../../lib/diff/diff-layout.svelte.js";
import type { DiffNav } from "../../lib/diff/diff-nav.js";
import type { DiffRow } from "../../lib/diff/diff-rows.js";
import { FullFileSelection } from "../../lib/diff/full-file-selection.svelte.js";
import type { LineGrip } from "../../lib/diff/line-grip.js";
import { lineMark } from "../../lib/diff/line-mark.js";
import { focusInEditable, keyChord } from "../../lib/keyboard.js";
import DiffSurface from "./DiffSurface.svelte";
import InlineCodeRow from "./InlineCodeRow.svelte";
import SelectionActions, { type LinesHistory } from "./SelectionActions.svelte";

interface Props extends DiffLayoutProps {
	/** Whether this view's keys act: false while its tab is behind another or
	 *  the rebase editor covers it, since its listener is on the window. */
	keysActive: boolean;
	/** Comments on the selected lines, by their places in the file's lines
	 *  flattened out of its hunks. */
	oncommentfullfile: (selectedIndices: ReadonlySet<number>) => void;
	onextendcomment: (selectedIndices: ReadonlySet<number>) => void;
	linesHistory: LinesHistory;
}

type LineRow = Extract<DiffRow, { readonly kind: "line" }>;

const props: Props = $props();

const layout = new InlineDiff(
	untrack(() => props),
	() => "full",
	// A file shown whole holds no change, so its old and new numbers agree.
	() => (props.diffKind === "current_file" ? 1 : 2),
);

export const nav: DiffNav = layout.view;

const selection = new FullFileSelection({
	file: () => props.file,
	onextend: (lines) => props.onextendcomment(lines),
});

// An allowlist, not a denylist: a diff kind the store cannot anchor a thread
// against must not gain the affordance by being forgotten here.
const kindTakesComments = $derived(
	props.diffKind === "commit" ||
		props.diffKind === "unstaged" ||
		props.diffKind === "current_file",
);
const commentable = $derived(props.takesComments && kindTakesComments);

const history = $derived(
	selection.empty ? null : props.linesHistory(props.file, selection.content),
);

const actionIndex = $derived(
	(commentable || history !== null) &&
		props.composer === null &&
		selection.newLineCount > 0
		? Math.max(...selection.lines)
		: null,
);

function comment() {
	if (!selection.empty) props.oncommentfullfile(selection.lines);
}

function commentFromKeys(e: KeyboardEvent) {
	if (!props.keysActive || focusInEditable(document.activeElement)) return;

	if (keyChord(e) !== "c" || !commentable) return;

	// The run a held press is dragging is not final until the release.
	if (actionIndex === null || selection.held) return;

	e.preventDefault();
	comment();
}

function gripOf({ line, flatIndex }: LineRow): LineGrip | null {
	if (line.new_lineno === null) return null;

	return {
		onmousedown: (e) => selection.press(flatIndex, e),
		onclick: (e) => selection.select(flatIndex, e),
	};
}

export function hasSelection(): boolean {
	return !selection.empty;
}

export function clearSelection() {
	selection.clear();
}
</script>

<svelte:window onkeydown={commentFromKeys} />

{#snippet actions()}
	<SelectionActions
		commentCount={commentable ? selection.newLineCount : null}
		{history}
		held={selection.held}
		oncomment={comment}
	/>
{/snippet}

{#snippet row(item: DiffRow, index: number)}
	{#if item.kind === "line"}
		<InlineCodeRow
			{layout}
			{item}
			{index}
			grip={gripOf(item)}
			mark={lineMark(item.flatIndex, (line) => selection.lines.has(line))}
			actions={actionIndex === item.flatIndex ? actions : undefined}
			lit={layout.view.flashLit(index)}
		/>
	{/if}
{/snippet}

<div class="full-file absolute inset-0"><DiffSurface {layout} {row} /></div>
