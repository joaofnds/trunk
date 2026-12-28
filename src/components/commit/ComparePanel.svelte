<script lang="ts">
import ArrowDown from "@lucide/svelte/icons/arrow-down";
import ArrowUpDown from "@lucide/svelte/icons/arrow-up-down";
import X from "@lucide/svelte/icons/x";
import { copySha } from "../../lib/clipboard.js";
import type {
	CommitDetail,
	DiffStat,
	FileStatus,
} from "../../lib/command-replies.js";
import type { FileKey } from "../../lib/files/file-status.js";
import Badge from "../../lib/ui/Badge.svelte";
import Button from "../../lib/ui/Button.svelte";
import PaneBar from "../../lib/ui/PaneBar.svelte";
import Age from "../Age.svelte";
import Avatar from "../Avatar.svelte";
import ChangedFileList from "../files/ChangedFileList.svelte";

interface Props {
	/** Left/old side of the compare; null is the empty tree (root-based range). */
	base: CommitDetail | null;
	repoPath: string;
	onfilehistory: (file: FileStatus) => void;
	target: CommitDetail;
	files: readonly FileStatus[];
	/** Whole-compare totals; null while they load (the bar shows counts only). */
	stat: DiffStat | null;
	selectedFile: FileKey | null;
	onfileselect: (path: FileKey) => void;
	onswap: () => void;
	onclose: () => void;
	treeViewEnabled: boolean;
	ontreeviewtoggle: () => void;
}

const {
	base,
	repoPath,
	onfilehistory,
	target,
	files,
	stat,
	selectedFile,
	onfileselect,
	onswap,
	onclose,
	treeViewEnabled,
	ontreeviewtoggle,
}: Props = $props();
</script>

{#snippet commitCard(commit: CommitDetail)}
	<div class="min-w-0">
		<div
			data-tooltip={commit.summary}
			data-tooltip-shows="when-cut"
			class="font-prose text-body font-semibold text-text line-clamp-2 wrap-anywhere"
			>{commit.summary}</div
		>
		<div
			class="flex items-center gap-2 mt-1 min-w-0 text-small text-text-muted"
		>
			<Avatar name={commit.author_name} size={18} />
			<span class="truncate">{commit.author_name}</span>
			<Age at={commit.author_timestamp} />
			<span class="flex-1"></span>
			<Badge tooltip="Copy SHA" onclick={() => copySha(commit.oid)}
				>{commit.short_oid}</Badge
			>
		</div>
	</div>
{/snippet}

<div class="w-full min-w-0 flex flex-col h-full overflow-hidden bg-surface">
	<PaneBar>
		<span class="truncate text-callout font-semibold text-text">Comparing</span>
		{#snippet actions()}
			<Button
				icon
				size="sm"
				variant="ghost"
				aria-label="Swap comparison direction"
				tooltip="Swap comparison direction"
				disabled={base === null}
				onclick={onswap}
				><ArrowUpDown /></Button
			>
			<Button
				icon
				size="sm"
				variant="ghost"
				aria-label="Close comparison"
				onclick={onclose}
				><X /></Button
			>
		{/snippet}
	</PaneBar>

	<div data-testid="compare-header" class="p-3 border-b border-border shrink-0">
		{#if base}
			{@render commitCard(base)}
		{:else}
			<div class="text-body font-semibold text-text-muted"
				>Before the first commit</div
			>
		{/if}
		<div
			aria-hidden="true"
			class="flex items-center gap-2 my-2 text-text-muted"
		>
			<span class="flex-1 border-t border-border"></span>
			<ArrowDown size={16} />
			<span class="flex-1 border-t border-border"></span>
		</div>
		{@render commitCard(target)}
	</div>

	{#key `${base?.oid ?? ""}/${target.oid}`}
		<ChangedFileList
			fill
			commentTallies={new Map()}
			{repoPath}
			{onfilehistory}
			{files}
			{stat}
			{selectedFile}
			{onfileselect}
			{treeViewEnabled}
			{ontreeviewtoggle}
		/>
	{/key}
</div>
