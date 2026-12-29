<script lang="ts">
import type { FileDiff } from "../../lib/command-replies.js";
import type { CommentOffer } from "../../lib/diff/comment-offers.js";
import type { HunkPart } from "../../lib/diff/hunk-commands.js";
import type { DiffHunks } from "../../lib/diff/hunk-layout.js";
import type { HunkPlace } from "../../lib/diff/line-selection.svelte.js";
import { takenOnlyWhole } from "../../lib/diff/taken-only-whole.js";
import type { PanelDiffKind } from "../../lib/files/diff-kind.js";
import { plural } from "../../lib/plural.js";
import { singleClick } from "../../lib/single-click.js";
import DiffActionButton from "./DiffActionButton.svelte";
import DiffActionGroup from "./DiffActionGroup.svelte";

interface Props {
	file: FileDiff;
	place: HunkPlace;
	diffKind: PanelDiffKind;
	commentOffer: CommentOffer;
	hunks: DiffHunks;
}

const { file, place, diffKind, commentOffer, hunks }: Props = $props();

const selected = $derived(hunks.selection.isIn(place));
const lineCount = $derived(selected ? hunks.selection.lines.size : 0);
const commentLineCount = $derived(
	lineCount > 0 ? (hunks.commentLineCount ?? lineCount) : 0,
);
const changeCount = $derived(selected ? hunks.selection.changes.length : 0);
const commented = $derived<HunkPart>(lineCount > 0 ? "lines" : "hunk");
const changed = $derived<HunkPart>(changeCount > 0 ? "lines" : "hunk");
const whole = $derived(takenOnlyWhole(file, place, changeCount));
const canChange = $derived(diffKind === "unstaged" || diffKind === "staged");
const canComment = $derived(commentOffer.kind !== "none");
const commentScope = $derived(scopeLabel(commentLineCount));
const changeScope = $derived(scopeLabel(changeCount));

function refusal(done: string): string | undefined {
	return whole === null ? undefined : `${whole} can only be ${done} whole`;
}

function scopeLabel(count: number): string {
	if (count === 0) return "Hunk";

	return plural(count, "line");
}

function partLabel(lines: number): string {
	return lines === 0 ? "hunk" : `lines (${lines})`;
}
</script>

{#snippet comment()}
	<DiffActionButton
		action="comment"
		tooltip={`Comment ${partLabel(commentLineCount)}`}
		disabledReason={commentOffer.kind === "refused"
			? commentOffer.reason
			: undefined}
		onclick={() => hunks.commands.comment(commented, place)}
	/>
{/snippet}

{#if canComment && (!canChange || commentScope !== changeScope)}
	<DiffActionGroup label={commentScope}> {@render comment()} </DiffActionGroup>
{/if}

{#if canChange}
	<DiffActionGroup label={changeScope}>
		{#if canComment && commentScope === changeScope}
			{@render comment()}
		{/if}
		{#if diffKind === "unstaged"}
			<DiffActionButton
				action="discard"
				tooltip={`Discard ${partLabel(changeCount)}`}
				disabledReason={refusal("discarded")}
				held={hunks.commands.busy}
				onclick={() => hunks.commands.change("discard", changed, place)}
			/>
			<DiffActionButton
				action="stage"
				tooltip={`Stage ${partLabel(changeCount)}`}
				disabledReason={refusal("staged")}
				held={hunks.commands.busy}
				onclick={(event) =>
					singleClick(event, () =>
						hunks.commands.change("stage", changed, place),
					)}
			/>
		{:else}
			<DiffActionButton
				action="unstage"
				tooltip={`Unstage ${partLabel(changeCount)}`}
				disabledReason={refusal("unstaged")}
				held={hunks.commands.busy}
				onclick={(event) =>
					singleClick(event, () =>
						hunks.commands.change("unstage", changed, place),
					)}
			/>
		{/if}
	</DiffActionGroup>
{/if}
