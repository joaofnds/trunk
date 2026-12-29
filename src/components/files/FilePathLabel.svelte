<script lang="ts">
import type { MarkedPath } from "../../lib/files/drop-folders.js";
import { getFileLabelStyle } from "../../lib/files/file-label-style.svelte.js";
import { splitFilePath } from "../../lib/files/file-path.js";
import type { PathMatch } from "../../lib/files/path-filter.js";
import FileNames from "./FileNames.svelte";
import FullPath from "./FullPath.svelte";
import PathFolders from "./PathFolders.svelte";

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
const renamed = $derived(previous !== null && previous.name !== current.name);

/** The letters matched in a part both paths have, which starts `shift` further on in
 *  the new one. */
function sharedMarks(shift: number): readonly number[] {
	const shifted = oldMarks.map((mark) => mark + shift);

	return Array.from(new Set([...marks, ...shifted])).sort((a, b) => a - b);
}

const folders = $derived.by((): readonly MarkedPath[] => {
	if (previous !== null && moved) {
		const source = {
			text: `${previous.directory || "."}/`,
			matchedPositions: oldMarks,
		};
		if (tree) return [source];

		return [
			source,
			{ text: `${current.directory || "."}/`, matchedPositions: marks },
		];
	}

	const directory = current.directory;
	if (tree || directory === "") return [];

	const matchedPositions = sharedMarks(0);
	const slash = matchedPositions.includes(directory.length) ? "/" : "";

	return [{ text: directory + slash, matchedPositions }];
});

const paths = $derived.by((): readonly MarkedPath[] => {
	const to = { text: path, matchedPositions: marks };

	return oldPath === null
		? [to]
		: [{ text: oldPath, matchedPositions: oldMarks }, to];
});

const named = $derived.by((): readonly MarkedPath[] => {
	if (oldPath === null || renamed) return paths;

	return [
		{ text: path, matchedPositions: sharedMarks(path.length - oldPath.length) },
	];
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
		<FullPath {paths} filtered={match !== undefined} />
	{:else}
		<FileNames paths={named} filtered={match !== undefined} />
		{#if folders.length > 0}
			<PathFolders
				{folders}
				showsOnlyOrigin={tree}
				filtered={match !== undefined}
				{besideAction}
			/>
		{/if}
	{/if}
</span>
