<script lang="ts">
import type { HunkPart } from "../../lib/diff/hunk-commands.js";
import type { DiffHunks } from "../../lib/diff/hunk-layout.js";
import type { HunkPlace } from "../../lib/diff/line-selection.svelte.js";
import type { PanelDiffKind } from "../../lib/files/diff-kind.js";
import { plural } from "../../lib/plural.js";
import { singleClick } from "../../lib/single-click.js";
import DiffActionButton from "./DiffActionButton.svelte";
import DiffActionGroup from "./DiffActionGroup.svelte";

interface Props {
	place: HunkPlace;
	diffKind: PanelDiffKind;
	takesComments: boolean;
	hunks: DiffHunks;
}

let { place, diffKind, takesComments, hunks }: Props = $props();

const selected = $derived(hunks.selection.isIn(place));
const lineCount = $derived(selected ? hunks.selection.lines.size : 0);
const changeCount = $derived(selected ? hunks.selection.changes.length : 0);
const commented = $derived<HunkPart>(lineCount > 0 ? "lines" : "hunk");
const changed = $derived<HunkPart>(changeCount > 0 ? "lines" : "hunk");
const canChange = $derived(diffKind === "unstaged" || diffKind === "staged");
const canComment = $derived(
	takesComments && (canChange || diffKind === "commit"),
);
const commentScope = $derived(scopeLabel(lineCount));
const changeScope = $derived(scopeLabel(changeCount));
const commentDisabledReason = $derived(
	diffKind === "commit" && hunks.isMerge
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
		onclick={() => hunks.commands.comment(commented, place)}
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
				disabled={hunks.commands.busy}
				onclick={() => hunks.commands.change("discard", changed, place)}
			/>
			<DiffActionButton
				action="stage"
				label={`Stage ${partLabel(changeCount)}`}
				disabled={hunks.commands.busy}
				onclick={(e) =>
					singleClick(e, () => hunks.commands.change("stage", changed, place))}
			/>
		{:else}
			<DiffActionButton
				action="unstage"
				label={`Unstage ${partLabel(changeCount)}`}
				disabled={hunks.commands.busy}
				onclick={(e) =>
					singleClick(e, () =>
						hunks.commands.change("unstage", changed, place),
					)}
			/>
		{/if}
	</DiffActionGroup>
{/if}
