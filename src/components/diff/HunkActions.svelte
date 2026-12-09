<script lang="ts">
// Only an in-flight operation disables a staging button. Staging rebuilds the
// diff with the view options the hunk was rendered under, so it finds the hunk
// the view showed, even with whitespace ignored (TRUNK-73).
import type { PanelDiffKind } from "../../lib/comment-matching.js";
import { singleClick } from "../../lib/single-click.js";
import DiffActionButton from "./DiffActionButton.svelte";
import DiffActionGroup from "./DiffActionGroup.svelte";

interface Props {
	path: string;
	hunkIdx: number;
	diffKind: PanelDiffKind;
	hasSelection: boolean;
	selectedCount: number;
	selectedChangeCount: number;
	takesComments: boolean;
	isMerge: boolean;
	hunkOperationInFlight: boolean;
	onstagehunk: (filePath: string, hunkIndex: number) => void;
	onunstagehunk: (filePath: string, hunkIndex: number) => void;
	ondiscardhunk: (filePath: string, hunkIndex: number) => void;
	onstagelines: (filePath: string, hunkIndex: number) => void;
	onunstagelines: (filePath: string, hunkIndex: number) => void;
	ondiscardlines: (filePath: string, hunkIndex: number) => void;
	oncommentlines: (filePath: string, hunkIndex: number) => void;
	oncommenthunk: (filePath: string, hunkIndex: number) => void;
}

let {
	path,
	hunkIdx,
	diffKind,
	hasSelection,
	selectedCount,
	selectedChangeCount,
	takesComments,
	isMerge,
	hunkOperationInFlight,
	onstagehunk,
	onunstagehunk,
	ondiscardhunk,
	onstagelines,
	onunstagelines,
	ondiscardlines,
	oncommentlines,
	oncommenthunk,
}: Props = $props();

// Staging acts only on changed lines, and a comment's selection may hold none.
const stagesLines = $derived(hasSelection && selectedChangeCount > 0);
const canChange = $derived(diffKind === "unstaged" || diffKind === "staged");
const canComment = $derived(
	takesComments && (canChange || diffKind === "commit"),
);
const commentScope = $derived(scopeLabel(hasSelection ? selectedCount : 0));
const changeScope = $derived(scopeLabel(stagesLines ? selectedChangeCount : 0));
const commentDisabledReason = $derived(
	diffKind === "commit" && isMerge
		? "Diff comments aren't available on merge commits"
		: undefined,
);

function scopeLabel(count: number): string {
	if (count === 0) return "Hunk";
	return `${count} ${count === 1 ? "line" : "lines"}`;
}
</script>

{#snippet comment()}
	<DiffActionButton
		action="comment"
		label={hasSelection ? `Comment Lines (${selectedCount})` : "Comment Hunk"}
		disabled={commentDisabledReason !== undefined}
		disabledReason={commentDisabledReason}
		onclick={() =>
			hasSelection
				? oncommentlines(path, hunkIdx)
				: oncommenthunk(path, hunkIdx)}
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
				label={stagesLines
					? `Discard Lines (${selectedChangeCount})`
					: "Discard Hunk"}
				disabled={hunkOperationInFlight}
				onclick={() =>
					stagesLines
						? ondiscardlines(path, hunkIdx)
						: ondiscardhunk(path, hunkIdx)}
			/>
			<DiffActionButton
				action="stage"
				label={stagesLines
					? `Stage Lines (${selectedChangeCount})`
					: "Stage Hunk"}
				disabled={hunkOperationInFlight}
				onclick={(e) =>
					singleClick(e, () =>
						stagesLines
							? onstagelines(path, hunkIdx)
							: onstagehunk(path, hunkIdx),
					)}
			/>
		{:else}
			<DiffActionButton
				action="unstage"
				label={stagesLines
					? `Unstage Lines (${selectedChangeCount})`
					: "Unstage Hunk"}
				disabled={hunkOperationInFlight}
				onclick={(e) =>
					singleClick(e, () =>
						stagesLines
							? onunstagelines(path, hunkIdx)
							: onunstagehunk(path, hunkIdx),
					)}
			/>
		{/if}
	</DiffActionGroup>
{/if}
