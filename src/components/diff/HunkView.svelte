<script lang="ts">
import { untrack } from "svelte";
import { InlineDiff } from "../../lib/diff/diff-layout.svelte.js";
import type { DiffNav } from "../../lib/diff/diff-nav.js";
import type { DiffRow } from "../../lib/diff/diff-rows.js";
import {
	type HunkLayoutProps,
	hunkLayoutRows,
	hunkLinePlace,
} from "../../lib/diff/hunk-layout.js";
import { hunkLineGrip } from "../../lib/diff/line-grip.js";
import { lineMark } from "../../lib/diff/line-mark.js";
import DiffHeaderRow from "./DiffHeaderRow.svelte";
import DiffSurface from "./DiffSurface.svelte";
import InlineCodeRow from "./InlineCodeRow.svelte";
import SelectionActions from "./SelectionActions.svelte";

const props: HunkLayoutProps = $props();

const layout = new InlineDiff(
	untrack(() => props),
	() => hunkLayoutRows(props, "hunk"),
	() => 2,
);

export const nav: DiffNav = layout.view;

function actionsOn(item: Extract<DiffRow, { kind: "line" }>) {
	const place = props.hunks.selectionActions;
	return place?.path === item.path &&
		place.hunkIndex === item.hunkIndex &&
		place.lineIndex === item.lineIndex
		? place
		: null;
}
</script>

{#snippet row(item: DiffRow, index: number)}
	{#if item.kind === "line"}
		{@const held = actionsOn(item)}
		{#snippet actions()}
			{#if held}
				<SelectionActions
					commentCount={held.commentCount}
					history={held.history}
					held={held.held}
					oncomment={() => props.hunks.commands.comment("lines", item)}
				/>
			{/if}
		{/snippet}
		<InlineCodeRow
			{layout}
			{item}
			{index}
			grip={hunkLineGrip(
				props.hunks.selection,
				hunkLinePlace(props.fileDiffs, item, item.lineIndex),
			)}
			mark={lineMark(item.lineIndex, (line) =>
				props.hunks.selection.has(item, line),
			)}
			actions={held ? actions : undefined}
		/>
	{:else if item.kind === "hunk-header" || item.kind === "file-header"}
		<DiffHeaderRow {item} view={props} lit={layout.view.flashLit(index)} />
	{/if}
{/snippet}

<div class="hunk-view absolute inset-0"><DiffSurface {layout} {row} /></div>
