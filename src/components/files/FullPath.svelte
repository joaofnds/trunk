<script lang="ts">
import { ContentWidth } from "../../lib/content-width.svelte.js";
import { cutNames } from "../../lib/files/cut-names.js";
import {
	DROPPED_FOLDERS_MARK,
	dropFolders,
	type MarkedPath,
} from "../../lib/files/drop-folders.js";
import { splitFilePath } from "../../lib/files/file-path.js";
import { arrowRoom, NAME_FONT, PATH_FONT } from "../../lib/files/label-room.js";
import { measureTextWidth, wholeWidth } from "../../lib/text-measure.js";
import CutName from "./CutName.svelte";
import ShortenedPath from "./ShortenedPath.svelte";

interface Props {
	/** The path of a file, after the one it had before where it was renamed. */
	paths: readonly MarkedPath[];
	filtered: boolean;
}

const { paths, filtered }: Props = $props();

const room = new ContentWidth();

const font = $derived(filtered ? NAME_FONT : PATH_FONT);

const arrowsRoom = $derived((paths.length - 1) * arrowRoom(font));

const widthOf = $derived((path: string) => {
	const { folders, name } = foldersAndName(path);

	return measureTextWidth(folders, font) + measureTextWidth(name, NAME_FONT);
});

const wholeRoom = $derived(
	paths.reduce((total, { text }) => total + widthOf(text), arrowsRoom),
);

const fitted = $derived(
	dropFolders(paths, room.px - arrowsRoom, widthOf).map(
		({ dropped, kept, matchedPositions }, at) => {
			const { folders, name } = foldersAndName(kept);

			return {
				folders: { dropped, kept: folders, matchedPositions },
				text: name,
				font: at === paths.length - 1 ? NAME_FONT : font,
				matchedPositions,
				offset: dropped.length + folders.length,
			};
		},
	),
);

const foldersRoom = $derived(
	fitted.reduce(
		(total, { folders: { dropped, kept } }) =>
			total + measureTextWidth((dropped && DROPPED_FOLDERS_MARK) + kept, font),
		0,
	),
);

const shown = $derived(cutNames(fitted, room.px - arrowsRoom - foldersRoom));

function foldersAndName(path: string): { folders: string; name: string } {
	const name = splitFilePath(path).name;

	return { folders: path.slice(0, path.length - name.length), name };
}
</script>

<span
	class="flex flex-1 items-baseline gap-1 min-w-0 overflow-hidden whitespace-nowrap"
	style:width={wholeWidth(wholeRoom)}
	{@attach room.follow}
>
	{#each shown as { cut, folders, matchedPositions, offset }, at}
		{@const former = at < shown.length - 1}
		{#if at > 0}
			{" "}<span class="text-text-muted">→</span>{" "}
		{/if}<span
			class={{ "text-text-muted": former }}
			data-testid={former ? undefined : "path-full"}
			><span class="text-text-muted"><ShortenedPath path={folders} /></span
			><span class={{ "font-semibold": !former && !filtered }}
				><CutName {cut} positions={matchedPositions} nameStart={offset} /></span
			></span
		>
	{/each}
</span>
