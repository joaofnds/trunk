<script lang="ts">
import { treeIndent } from "../../lib/chrome-heights.js";
import { getFileLabelStyle } from "../../lib/files/file-label-style.svelte.js";
import { filePathText } from "../../lib/files/file-path.js";
import type { LineCount } from "../../lib/files/line-counts.js";
import type { FilteredFile } from "../../lib/files/path-filter.js";
import {
	type ReviewTally,
	tallyTotal,
} from "../../lib/review/review-filter.js";
import Row, { type RowRole } from "../../lib/ui/Row.svelte";
import CommentBadge from "../CommentBadge.svelte";
import FilePathLabel from "./FilePathLabel.svelte";
import HiddenWhitespaceMark from "./HiddenWhitespaceMark.svelte";
import LineCounts from "./LineCounts.svelte";
import StageButton, { type RowStaging } from "./StageButton.svelte";
import StatusLetter from "./StatusLetter.svelte";

interface Props {
	file: FilteredFile;
	role: RowRole;
	isLoading: boolean;
	staging: RowStaging | null;
	onclick: () => void;
	onfocus: () => void;
	oncontextmenu: (event: MouseEvent) => void;
	depth: number;
	selected: boolean;
	commentTally: ReviewTally | null;
	lines: LineCount;
}

const {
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
	lines,
}: Props = $props();

const hiddenChanges = $derived(file.hidden_whitespace_changes ?? 0);
const escaped = $derived(Boolean(file.path_bytes ?? file.old_path_bytes));
const marked = $derived(
	escaped || hiddenChanges > 0 || tallyTotal(commentTally) > 0,
);

const labels = getFileLabelStyle();
const keepsActionRoom = $derived(
	marked || (role === "option" && labels.current === "full-path"),
);

function openMenu(event: MouseEvent) {
	event.preventDefault();
	oncontextmenu(event);
}
</script>

{#snippet action()}
	{#if staging}
		<StageButton
			{staging}
			what="file"
			busy={isLoading}
			oncontextmenu={openMenu}
		/>
	{/if}
{/snippet}

<Row
	data-testid="staging-file"
	data-path={file.path}
	variant="item"
	{role}
	{selected}
	busy={isLoading}
	indent={treeIndent(depth)}
	aria-level={role === "treeitem" ? depth + 1 : undefined}
	aria-description={role === "treeitem" ? file.path : undefined}
	onclick={() => onclick()}
	onfocus={() => onfocus()}
	oncontextmenu={openMenu}
	actions={staging ? action : undefined}
	{keepsActionRoom}
>
	<StatusLetter status={file.status} busy={isLoading} />

	<FilePathLabel
		path={filePathText(file.path, file.path_bytes)}
		oldPath={file.old_path && filePathText(file.old_path, file.old_path_bytes)}
		match={file.match}
		tree={role === "treeitem"}
		besideAction={staging !== null && !keepsActionRoom}
	/>

	{#if escaped}
		<span
			class="shrink-0 text-caption text-text-muted"
			data-tooltip="This path contains bytes outside UTF-8"
			>Byte escapes</span
		>
	{/if}

	<HiddenWhitespaceMark changes={hiddenChanges} />
	<CommentBadge tally={commentTally} />
	<LineCounts {lines} />
</Row>
