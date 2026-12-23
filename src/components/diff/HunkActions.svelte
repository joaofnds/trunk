<script lang="ts">
import type { HunkCommands, HunkPart } from "../../lib/diff/hunk-commands.js";
import type {
	HunkPlace,
	SelectedLines,
} from "../../lib/diff/line-selection.svelte.js";
import { plural } from "../../lib/plural.js";
// Only an in-flight operation disables a staging button. Staging rebuilds the
// diff with the view options the hunk was rendered under, so it finds the hunk
// the view showed, even with whitespace ignored.
import type { PanelDiffKind } from "../../lib/review/comment-matching.js";
import { singleClick } from "../../lib/single-click.js";
import DiffActionButton from "./DiffActionButton.svelte";
import DiffActionGroup from "./DiffActionGroup.svelte";

interface Props {
	place: HunkPlace;
	diffKind: PanelDiffKind;
	selection: SelectedLines;
	takesComments: boolean;
	isMerge: boolean;
	commands: HunkCommands;
}

let { place, diffKind, selection, takesComments, isMerge, commands }: Props =
	$props();

const selected = $derived(selection.isIn(place));
const lineCount = $derived(selected ? selection.lines.size : 0);
// Staging acts only on changed lines, and a comment's selection may hold none.
const changeCount = $derived(selected ? selection.changes.length : 0);
const commented = $derived<HunkPart>(lineCount > 0 ? "lines" : "hunk");
const changed = $derived<HunkPart>(changeCount > 0 ? "lines" : "hunk");
const canChange = $derived(diffKind === "unstaged" || diffKind === "staged");
const canComment = $derived(
	takesComments && (canChange || diffKind === "commit"),
);
const commentScope = $derived(scopeLabel(lineCount));
const changeScope = $derived(scopeLabel(changeCount));
const commentDisabledReason = $derived(
	diffKind === "commit" && isMerge
		? "Diff comments aren't available on merge commits"
		: undefined,
);

function scopeLabel(count: number): string {
	if (count === 0) return "Hunk";
	return plural(count, "line");
}

function partLabel(lines: number): string {
	return lines === 0 ? "Hunk" : `Lines (${lines})`;
}
</script>

{#snippet comment()}
	<DiffActionButton
		action="comment"
		label={`Comment ${partLabel(lineCount)}`}
		disabled={commentDisabledReason !== undefined}
		disabledReason={commentDisabledReason}
		onclick={() => commands.comment(commented, place)}
	/>
{/snippet}

{#if canComment && (!canChange || commentScope !== changeScope)}
	<DiffActionGroup label={commentScope} header>
		{@render comment()}
	</DiffActionGroup>
{/if}

{#if canChange}
	<DiffActionGroup label={changeScope} header>
		{#if canComment && commentScope === changeScope}
			{@render comment()}
		{/if}
		{#if diffKind === "unstaged"}
			<DiffActionButton
				action="discard"
				label={`Discard ${partLabel(changeCount)}`}
				disabled={commands.busy}
				onclick={() => commands.change("discard", changed, place)}
			/>
			<DiffActionButton
				action="stage"
				label={`Stage ${partLabel(changeCount)}`}
				disabled={commands.busy}
				onclick={(e) =>
					singleClick(e, () => commands.change("stage", changed, place))}
			/>
		{:else}
			<DiffActionButton
				action="unstage"
				label={`Unstage ${partLabel(changeCount)}`}
				disabled={commands.busy}
				onclick={(e) =>
					singleClick(e, () => commands.change("unstage", changed, place))}
			/>
		{/if}
	</DiffActionGroup>
{/if}
