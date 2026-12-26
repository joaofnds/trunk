<script lang="ts">
import { getFileLabelStyle } from "../../lib/files/file-label-style.svelte.js";
import { splitFilePath } from "../../lib/files/file-path.js";
import type { PathMatch } from "../../lib/files/path-filter.js";
import PathMatchText from "./PathMatchText.svelte";

interface Props {
	path: string;
	oldPath?: string | null;
	tree?: boolean;
	match?: PathMatch | undefined;
}

const { path, oldPath = null, tree = false, match }: Props = $props();

const style = getFileLabelStyle();
const fullPath = $derived(!tree && style.current === "full-path");
const current = $derived(splitFilePath(path));
const previous = $derived(oldPath === null ? null : splitFilePath(oldPath));
const moved = $derived(
	!fullPath && previous !== null && previous.directory !== current.directory,
);
const from = $derived(fullPath ? oldPath : previous?.name);
const to = $derived(fullPath ? path : current.name);
const title = $derived(oldPath === null ? path : `${oldPath} → ${path}`);
const toOffset = $derived(path.length - to.length);
const fromOffset = $derived(oldPath && from ? oldPath.length - from.length : 0);

function sharedPositions(shift: number) {
	if (!match?.oldPath.length) return match?.path;

	const positions = new Set(match.path);
	for (const position of match.oldPath) positions.add(position + shift);
	return Array.from(positions).sort((a, b) => a - b);
}

const namePositions = $derived(
	from === to ? sharedPositions(toOffset - fromOffset) : match?.path,
);
const directoryPositions = $derived(
	previous && !moved ? sharedPositions(0) : match?.path,
);

const CONTEXT =
	"flex flex-1 items-baseline gap-1 min-w-0 overflow-hidden text-text-muted";
</script>

{#snippet label(text: string, positions?: readonly number[], offset = 0)}
	<bdi
		>{#if positions?.length}
			<PathMatchText {text} {positions} {offset} />
		{:else}
			{text}
		{/if}</bdi
	>
{/snippet}

{#snippet piece(text: string, positions?: readonly number[], offset = 0)}
	{#if positions?.length}
		<PathMatchText {text} {positions} {offset} />
	{:else}
		{text}
	{/if}
{/snippet}

{#snippet fullPathLabel(
	text: string,
	positions?: readonly number[],
	offset = 0,
)}
	{@const parts = splitFilePath(text)}
	{@const folders = parts.directory ? `${parts.directory}/` : ""}
	<bdi
		>{#if folders}
			<span class="text-text-muted"
				>{@render piece(folders, positions, offset)}</span
			>
		{/if}<span class:font-semibold={!match}
			>{@render piece(parts.name, positions, offset + folders.length)}</span
		></bdi
	>
{/snippet}

{#snippet directory(value: string, positions?: readonly number[])}
	<span class="directory">
		{#if value}
			{@const suffix = moved || positions?.includes(value.length) ? "/" : ""}
			{@render label(value + suffix, positions)}
		{:else}
			<bdi>./</bdi>
		{/if}
	</span>
{/snippet}

<span
	class="flex flex-1 items-baseline gap-2 min-w-0 overflow-hidden text-small"
	data-tooltip={title}
>
	<span class="flex items-baseline gap-1 min-w-0 overflow-hidden text-callout">
		{#if from && from !== to}
			<span class="leaf former"
				>{@render label(from, match?.oldPath, fromOffset)}</span
			>
			<span class="flex-none text-text-muted">→</span>
		{/if}
		{#if fullPath}
			<span class="leaf"
				>{@render fullPathLabel(to, namePositions, toOffset)}</span
			>
		{:else}
			<span class="leaf" class:font-semibold={!match} data-testid="path-leaf"
				>{@render label(to, namePositions, toOffset)}</span
			>
		{/if}
	</span>
	{#if previous && moved}
		<span class={CONTEXT}>
			{#if tree}
				<span class="flex-none text-text-muted">from</span>
			{/if}
			{@render directory(previous.directory, match?.oldPath)}
			{#if !tree}
				<span class="flex-none text-text-muted">→</span>
				{@render directory(current.directory, match?.path)}
			{/if}
		</span>
	{:else if !tree && !fullPath && current.directory}
		<span class={CONTEXT}
			>{@render directory(current.directory, directoryPositions)}</span
		>
	{/if}
</span>

<style>
.leaf,
.directory {
	min-width: 0;
	overflow: hidden;
	white-space: nowrap;
	text-overflow: ellipsis;
	/* Clip the far end of a directory prefix (or an overlong basename) first.
	   The isolated text keeps its own reading direction, including in RTL names. */
	direction: rtl;
	text-align: left;
}

.former {
	flex: 1 1 0;
	min-width: 2ch;
	max-width: max-content;
	color: var(--color-text-muted);
	direction: ltr;
}
</style>
