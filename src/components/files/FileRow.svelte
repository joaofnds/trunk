<script lang="ts">
import { treeIndent } from "../../lib/chrome-heights.js";
import { filePathText } from "../../lib/files/file-path.js";
import type { FilteredFile } from "../../lib/files/path-filter.js";
import { STATUS_BADGES } from "../../lib/files/status-badges.js";
import type { ReviewTally } from "../../lib/review/review-filter.js";
import Row, { type RowRole } from "../../lib/ui/Row.svelte";
import CommentBadge from "../CommentBadge.svelte";
import FilePathLabel from "./FilePathLabel.svelte";
import StageButton, { type RowStaging } from "./StageButton.svelte";

interface Props {
	file: FilteredFile;
	role: RowRole;
	isLoading: boolean;
	staging: RowStaging | undefined;
	onclick: () => void;
	onfocus: () => void;
	oncontextmenu: (e: MouseEvent) => void;
	depth: number;
	selected: boolean;
	commentTally: ReviewTally | null;
}

let {
	file,
	role,
	isLoading,
	staging,
	onclick,
	onfocus,
	oncontextmenu,
	depth,
	selected,
	commentTally,
}: Props = $props();

let badge = $derived(STATUS_BADGES[file.status]);

let badgeBg = $derived(
	isLoading
		? "transparent"
		: `color-mix(in oklch, ${badge.color} 6%, transparent)`,
);

function openMenu(e: MouseEvent) {
	e.preventDefault();
	oncontextmenu(e);
}
</script>

{#snippet action()}
	{#if staging}
		<StageButton {staging} what="file" oncontextmenu={openMenu} />
	{/if}
{/snippet}

<Row
	data-testid="staging-file"
	data-path={file.path}
	variant="item"
	{role}
	{selected}
	tone={isLoading ? "muted" : "plain"}
	indent={treeIndent(depth)}
	tabindex={-1}
	aria-level={role === "treeitem" ? depth + 1 : undefined}
	aria-description={role === "treeitem" ? file.path : undefined}
	onclick={() => onclick()}
	onfocus={() => onfocus()}
	oncontextmenu={openMenu}
	actions={staging && !isLoading ? action : undefined}
>
	<span
		class="shrink-0 inline-flex items-center justify-center size-4 rounded font-mono font-semibold text-caption leading-none"
		style:color={isLoading ? "var(--color-text-muted)" : badge.color}
		style:background={badgeBg}
		>{badge.letter}</span
	>

	<FilePathLabel
		path={filePathText(file.path, file.path_bytes)}
		oldPath={file.old_path && filePathText(file.old_path, file.old_path_bytes)}
		match={file.match}
		tree={role === "treeitem"}
	/>

	{#if file.path_bytes || file.old_path_bytes}
		<span
			class="shrink-0 text-caption text-text-muted"
			title="This path contains bytes outside UTF-8"
			>Byte escapes</span
		>
	{/if}

	<CommentBadge tally={commentTally} />
</Row>
