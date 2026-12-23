<script lang="ts">
import ChevronDown from "@lucide/svelte/icons/chevron-down";
import ChevronUp from "@lucide/svelte/icons/chevron-up";
import RotateCcw from "@lucide/svelte/icons/rotate-ccw";
import X from "@lucide/svelte/icons/x";
import { onMac } from "../../lib/keyboard.js";
import type { MergeFile } from "../../lib/merge/merge-file.svelte.js";
import { MERGE_LINE_HEIGHT } from "../../lib/merge/merge-line-height.js";
import type { MergePanes } from "../../lib/merge/merge-panes.svelte.js";
import type { MergeResolution } from "../../lib/merge/merge-resolution.svelte.js";
import type { MergeRows } from "../../lib/merge/merge-rows.svelte.js";
import { plural } from "../../lib/plural.js";
import Button from "../../lib/ui/Button.svelte";
import ButtonGroup from "../../lib/ui/ButtonGroup.svelte";
import Popover from "../../lib/ui/Popover.svelte";
import StatusPill from "../../lib/ui/StatusPill.svelte";
import StateGlyph from "../review/StateGlyph.svelte";
import MergeOutput from "./MergeOutput.svelte";

interface Props {
	path: string;
	file: MergeFile;
	resolution: MergeResolution;
	rows: MergeRows;
	panes: MergePanes;
	showInvisibles: boolean;
	onclose: () => void;
}

const { path, file, resolution, rows, panes, showInvisibles, onclose }: Props =
	$props();

const conflicts = $derived(resolution.conflicts);
const unresolved = $derived(resolution.unresolved);

/** The conflict whose choices ride its place in the output: the one the reader
 *  is at, or the first one left. */
const offered = $derived.by(() => {
	const seams = resolution.layout?.seams ?? [];
	const here = seams.find(({ region }) => region === panes.region);
	return (here ?? seams[0])?.region;
});

function type(event: Event, start?: number) {
	const field = event.target as HTMLTextAreaElement;
	resolution.type({
		value: field.value,
		range: start === undefined ? undefined : { start, end: field.selectionEnd },
		inputType: (event as InputEvent).inputType,
	});
}
</script>

{#snippet choices(region: number)}
	{@const number = conflicts.indexOf(region) + 1}
	<Popover variant="bar">
		<fieldset
			aria-label="Resolve conflict {number}"
			class="flex items-center gap-2 p-1"
		>
			<StatusPill
				><StateGlyph state="open" size={12} />Conflict {number}</StatusPill
			>
			<ButtonGroup size="sm">
				<Button
					joined
					size="sm"
					variant="accent"
					disabled={file.saving}
					onclick={() => resolution.toggleSide("ours", region)}
					>Take Current</Button
				>
				<Button
					joined
					size="sm"
					disabled={file.saving}
					onclick={() => resolution.takeBoth(region)}
					>Take Both</Button
				>
				<Button
					joined
					size="sm"
					variant="incoming"
					disabled={file.saving}
					onclick={() => resolution.toggleSide("theirs", region)}
					>Take Incoming</Button
				>
			</ButtonGroup>
		</fieldset>
	</Popover>
{/snippet}

{#snippet standing()}
	{#if resolution.needsReview}
		<span class="text-caption text-text-muted whitespace-nowrap"
			>{plural(unresolved, "block")} to review</span
		>
	{:else if unresolved > 0}
		<span class="text-caption text-warning whitespace-nowrap"
			>{plural(unresolved, "conflict")} left</span
		>
	{:else if resolution.typed}
		<span class="text-caption text-text-muted whitespace-nowrap"
			>Manual edit</span
		>
	{:else if conflicts.length > 0}
		<span
			class="flex items-center gap-1 text-caption text-success whitespace-nowrap"
			><StateGlyph state="done" size={12} />All resolved</span
		>
	{/if}
{/snippet}

<div class="flex-1 flex flex-col min-h-0 border-t border-border">
	<div
		class="bg-surface shadow-hairline flex flex-wrap output-bar items-center px-2 gap-x-2 shrink-0"
	>
		<span class="flex flex-1 items-center text-callout text-text-muted"
			>Output</span
		>
		<div class="flex items-center gap-1">
			{@render standing()}
			<Button
				icon
				size="sm"
				variant="ghost"
				disabled={file.saving}
				onclick={() => resolution.reset()}
				aria-label="Reset merge selections"
				title="Clear every conflict's selection"
				><RotateCcw size={14} /></Button
			>
			{#if conflicts.length > 0}
				<Button
					icon
					size="sm"
					variant="ghost"
					onclick={() => panes.previous()}
					disabled={!panes.hasPrevious}
					aria-label="Previous conflict"
					aria-keyshortcuts="["
					tooltip="Previous conflict ([)"
					><ChevronUp size={16} /></Button
				>
				<span class="text-small text-text-muted whitespace-nowrap"
					>{panes.conflict + 1}/{conflicts.length}</span
				>
				<Button
					icon
					size="sm"
					variant="ghost"
					onclick={() => panes.next()}
					disabled={!panes.hasNext}
					aria-label="Next conflict"
					aria-keyshortcuts="]"
					tooltip="Next conflict (])"
					><ChevronDown size={16} /></Button
				>
			{/if}
		</div>

		<div class="ml-auto flex items-center gap-2 justify-end">
			<Button
				size="sm"
				variant="success"
				onclick={() => file.save()}
				busy={file.saving}
				disabled={!resolution.settled}
				aria-keyshortcuts={onMac() ? "Meta+Enter" : "Control+Enter"}
				>{resolution.needsReview
					? "Review and Save…"
					: "Save and Mark Resolved"}</Button
			>
			<Button
				icon
				size="sm"
				variant="ghost"
				onclick={onclose}
				aria-label="Close merge editor"
				><X size={16} /></Button
			>
		</div>
	</div>

	{#key path}
		<MergeOutput
			filePath={path}
			text={resolution.output}
			readonly={file.held}
			lineHeight={MERGE_LINE_HEIGHT}
			wordWrap={rows.wraps}
			{showInvisibles}
			bind:element={() => panes.output, (element) => panes.placeOutput(element)}
			bind:wrapColumns={
				() => panes.outputColumns,
				(columns) => panes.wrapOutput(columns)
			}
			sources={resolution.layout?.sources}
			seams={resolution.layout?.seams}
			chooser={offered === undefined
				? null
				: { region: offered, content: choices }}
			oninput={type}
			onscroll={() => panes.follow("output")}
		/>
	{/key}
</div>

<style>
.output-bar > * {
	min-height: var(--bar-h);
}
</style>
