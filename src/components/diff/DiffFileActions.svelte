<script lang="ts">
import type { ShownDiff } from "../../lib/repo/shown-diff.svelte.js";
import type { StagingAction } from "../../lib/repo/working-tree-file.js";
import type { PanelDiffKind } from "../../lib/review/comment-matching.js";
import { singleClick } from "../../lib/single-click.js";
import DiffActionButton from "./DiffActionButton.svelte";
import DiffActionGroup from "./DiffActionGroup.svelte";

interface Props {
	shown: Pick<ShownDiff, "file" | "byteEscaped">;
	diffKind: PanelDiffKind;
	takesComments: boolean;
	ignoreWhitespace: boolean;
	/** Whether a staging action is under way. */
	staging: boolean;
	onstaging: (action: StagingAction) => void;
	oncomment: () => void;
}

let {
	shown,
	diffKind,
	takesComments,
	ignoreWhitespace,
	staging,
	onstaging,
	oncomment,
}: Props = $props();

const stagingBlocked = $derived(
	ignoreWhitespace && !shown.file?.is_binary
		? "Staging is disabled while whitespace changes are ignored"
		: undefined,
);
</script>

<DiffActionGroup label="File" header>
	{#if takesComments}
		<DiffActionButton
			action="comment"
			label="Comment File"
			disabled={shown.byteEscaped}
			disabledReason={shown.byteEscaped
				? "Comments require a UTF-8 file path"
				: undefined}
			onclick={oncomment}
		/>
	{/if}
	{#if diffKind === "unstaged"}
		<DiffActionButton
			action="discard"
			label="Discard File"
			disabled={staging}
			onclick={() => onstaging("discard")}
		/>
		<DiffActionButton
			action="stage"
			label="Stage File"
			disabled={staging || stagingBlocked !== undefined}
			disabledReason={stagingBlocked}
			onclick={(event) => singleClick(event, () => onstaging("stage"))}
		/>
	{:else if diffKind === "staged"}
		<DiffActionButton
			action="unstage"
			label="Unstage File"
			disabled={staging || stagingBlocked !== undefined}
			disabledReason={stagingBlocked}
			onclick={(event) => singleClick(event, () => onstaging("unstage"))}
		/>
	{/if}
</DiffActionGroup>
