<script lang="ts">
import type { MarkedPath } from "../../lib/files/drop-folders.js";
import { getFileLabelStyle } from "../../lib/files/file-label-style.svelte.js";
import { splitFilePath } from "../../lib/files/file-path.js";
import type { PathMatch } from "../../lib/files/path-filter.js";
import FullPath from "./FullPath.svelte";
import PathFolders from "./PathFolders.svelte";
import PathMatchText from "./PathMatchText.svelte";

interface Props {
	path: string;
	oldPath?: string | null;
	tree?: boolean;
	match?: PathMatch | undefined;
	/** Whether a button takes its place from the label while the pointer is over the row.
	 *  A folder leaves it that room before, so none goes away under the pointer. */
	besideAction?: boolean;
}

const {
	path,
	oldPath = null,
	tree = false,
	match = undefined,
	besideAction = false,
}: Props = $props();

const style = getFileLabelStyle();
const fullPath = $derived(!tree && style.current === "full-path");
const current = $derived(splitFilePath(path));
const previous = $derived(oldPath === null ? null : splitFilePath(oldPath));
const title = $derived(oldPath === null ? path : `${oldPath} → ${path}`);
const marks = $derived(match?.path ?? []);
const oldMarks = $derived(match?.oldPath ?? []);
const moved = $derived(
	previous !== null && previous.directory !== current.directory,
);
const formerName = $derived(
	previous === null || previous.name === current.name ? null : previous.name,
);
const nameStart = $derived(path.length - current.name.length);
const formerNameStart = $derived(
	oldPath === null || previous === null
		? 0
		: oldPath.length - previous.name.length,
);

/** The letters matched in a part both paths have, which starts `shift` further on in
 *  the new one. */
function sharedMarks(shift: number): readonly number[] {
	const shifted = oldMarks.map((mark) => mark + shift);

	return Array.from(new Set([...marks, ...shifted])).sort((a, b) => a - b);
}

const nameMarks = $derived(
	formerName === null ? sharedMarks(nameStart - formerNameStart) : marks,
);

const folders = $derived.by((): readonly MarkedPath[] => {
	if (previous !== null && moved) {
		const source = {
			text: `${previous.directory || "."}/`,
			positions: oldMarks,
		};
		if (tree) return [source];

		return [source, { text: `${current.directory || "."}/`, positions: marks }];
	}

	const directory = current.directory;
	if (tree || directory === "") return [];

	const positions = sharedMarks(0);
	const slash = positions.includes(directory.length) ? "/" : "";
	return [{ text: directory + slash, positions }];
});

const fullPaths = $derived.by((): readonly MarkedPath[] => {
	const to = { text: path, positions: marks };

	return oldPath === null ? [to] : [{ text: oldPath, positions: oldMarks }, to];
});
</script>

<!-- One line of a label that wraps, so folders with no room for a few of their
     letters fall to the next line, out of sight. -->
<span
	class="flex h-lh flex-1 flex-wrap items-baseline gap-2 min-w-0 overflow-hidden text-callout"
	data-tooltip={title}
	data-tooltip-shows={tree ? undefined : "when-cut"}
>
	{#if fullPath}
		<FullPath paths={fullPaths} filtered={match !== undefined} />
	{:else}
		<span class="flex items-baseline gap-1 min-w-0 overflow-hidden">
			{#if formerName !== null}
				<span class="former truncate text-text-muted"
					><bdi
						><PathMatchText
							text={formerName}
							positions={oldMarks}
							offset={formerNameStart}
						/></bdi
					></span
				>
				<span class="flex-none text-text-muted">→</span>
			{/if}
			<span
				class="cut-front"
				class:font-semibold={!match}
				data-testid="path-leaf"
				><PathMatchText
					text={current.name}
					positions={nameMarks}
					offset={nameStart}
				/></span
			>
		</span>
		{#if folders.length > 0}
			<PathFolders
				{folders}
				origin={tree}
				filtered={match !== undefined}
				{besideAction}
			/>
		{/if}
	{/if}
</span>

<style>
.former {
	flex: 1 1 0;
	min-width: 2ch;
	max-width: max-content;
}
</style>
