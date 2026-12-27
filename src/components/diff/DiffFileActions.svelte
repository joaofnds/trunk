<script lang="ts">
import type { CommentOffer } from "../../lib/diff/comment-offers.js";
import type { ShownDiff } from "../../lib/diff/shown-diff.svelte.js";
import { singleClick } from "../../lib/single-click.js";
import type { StagingAction } from "../../lib/staging/working-tree-file.js";
import DiffActionButton from "./DiffActionButton.svelte";
import DiffActionGroup from "./DiffActionGroup.svelte";

interface Props {
	shown: Pick<ShownDiff, "kind" | "file">;
	commentOffer: CommentOffer;
	ignoreWhitespace: boolean;
	staging: boolean;
	onstaging: (action: StagingAction) => void;
	oncomment: () => void;
}

const {
	shown,
	commentOffer,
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

<DiffActionGroup label="File">
	{#if commentOffer.kind !== "none"}
		<DiffActionButton
			action="comment"
			tooltip="Comment file"
			disabledReason={commentOffer.kind === "refused"
				? commentOffer.reason
				: undefined}
			onclick={oncomment}
		/>
	{/if}
	{#if shown.kind === "unstaged"}
		<DiffActionButton
			action="discard"
			tooltip="Discard file"
			disabled={staging}
			onclick={() => onstaging("discard")}
		/>
		<DiffActionButton
			action="stage"
			tooltip="Stage file"
			disabled={staging}
			disabledReason={stagingBlocked}
			onclick={(event) => singleClick(event, () => onstaging("stage"))}
		/>
	{:else if shown.kind === "staged"}
		<DiffActionButton
			action="unstage"
			tooltip="Unstage file"
			disabled={staging}
			disabledReason={stagingBlocked}
			onclick={(event) => singleClick(event, () => onstaging("unstage"))}
		/>
	{/if}
</DiffActionGroup>
