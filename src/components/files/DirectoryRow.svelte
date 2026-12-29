<script lang="ts">
import { treeIndent } from "../../lib/chrome-heights.js";
import { hiddenIn } from "../../lib/diff/hidden-whitespace.js";
import type { DirectoryNode } from "../../lib/files/build-tree.js";
import { filesIn } from "../../lib/files/build-tree.js";
import { textPath } from "../../lib/files/file-status.js";
import {
	type FileLineCounts,
	linesChangedIn,
} from "../../lib/files/line-counts.js";
import type { FileTallies } from "../../lib/review/comment-tallies.js";
import { tallyInSubtree } from "../../lib/review/comment-tallies.js";
import { tallyTotal } from "../../lib/review/review-filter.js";
import FoldChevron from "../../lib/ui/FoldChevron.svelte";
import Row from "../../lib/ui/Row.svelte";
import CommentBadge from "../CommentBadge.svelte";
import HiddenWhitespaceMark from "./HiddenWhitespaceMark.svelte";
import LineCounts from "./LineCounts.svelte";
import PathMatchText from "./PathMatchText.svelte";
import StageButton, { type RowStaging } from "./StageButton.svelte";

interface Props {
	node: DirectoryNode;
	depth: number;
	expanded: boolean;
	selected: boolean;
	filtering: boolean;
	ontoggle: () => void;
	staging: RowStaging | null;
	oncontextmenu: ((event: MouseEvent) => void) | null;
	commentTallies: FileTallies;
	lineCounts: FileLineCounts;
	isLoading: boolean;
}

const {
	node,
	depth,
	expanded,
	selected,
	filtering,
	ontoggle,
	staging,
	oncontextmenu,
	commentTallies,
	lineCounts,
	isLoading,
}: Props = $props();

const files = $derived(filesIn(node.children));

const commentTally = $derived(tallyInSubtree(node.children, commentTallies));
const hiddenChanges = $derived(hiddenIn(files));
const marked = $derived(
	!expanded && (hiddenChanges > 0 || tallyTotal(commentTally) > 0),
);

// WebKit leaves a clicked button unfocused, and the focus is what sends Enter
// and Space to this directory instead of to the list's cursor.
function toggle(event: MouseEvent & { currentTarget: HTMLButtonElement }) {
	event.currentTarget.focus({ preventScroll: true });
	ontoggle();
}

function openMenu(event: MouseEvent) {
	if (!oncontextmenu) return;

	event.preventDefault();
	oncontextmenu(event);
}
</script>

{#snippet action()}
	{#if staging}
		<StageButton
			{staging}
			what="directory"
			busy={isLoading}
			oncontextmenu={openMenu}
		/>
	{/if}
{/snippet}

<Row
	variant="parent"
	role="treeitem"
	{selected}
	busy={isLoading}
	indent={treeIndent(depth)}
	aria-expanded={expanded}
	aria-level={depth + 1}
	onclick={toggle}
	oncontextmenu={openMenu}
	actions={staging ? action : undefined}
	reveal="pointer"
	keepsActionRoom={marked}
>
	<span class="inline-flex items-center text-text-muted w-3 min-w-3">
		<FoldChevron open={expanded} />
	</span>
	<span
		class="overflow-hidden text-ellipsis whitespace-nowrap"
		class:font-medium={!filtering}
	>
		{#if node.positions.length > 0}
			<PathMatchText text={node.name} positions={node.positions} />
		{:else}
			{node.name}
		{/if}
	</span>
	{#if textPath(node.path) === null}
		<span
			class="shrink-0 text-caption text-text-muted"
			data-tooltip="This directory name contains bytes outside UTF-8"
			>Byte escapes</span
		>
	{/if}
	<span class="text-text-muted text-small font-regular shrink-0"
		>({files.length})</span
	>
	<span class="flex-1"></span>
	{#if !expanded}
		<HiddenWhitespaceMark changes={hiddenChanges} />
		<CommentBadge tally={commentTally} />
	{/if}
	<LineCounts lines={linesChangedIn(files, lineCounts)} />
</Row>
