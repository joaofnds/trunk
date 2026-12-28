<script lang="ts" module>
import type { TextFont } from "../../lib/text-measure.js";

const FONT: TextFont = { family: "sans", weight: "regular", step: "callout" };
const NAME_FONT: TextFont = { ...FONT, weight: "semibold" };
</script>

<script lang="ts">
import { ContentWidth } from "../../lib/content-width.svelte.js";
import {
	dropFolders,
	type MarkedPath,
	type ShownPath,
} from "../../lib/files/drop-folders.js";
import { splitFilePath } from "../../lib/files/file-path.js";
import { arrowRoom, wholeWidth } from "../../lib/files/label-room.js";
import { measureTextWidth } from "../../lib/text-measure.js";
import PathMatchText from "./PathMatchText.svelte";
import ShortenedPath from "./ShortenedPath.svelte";

interface Props {
	/** The path of a file, after the one it had before where it was renamed. */
	paths: readonly MarkedPath[];
	filtered: boolean;
}

const { paths, filtered }: Props = $props();

const room = new ContentWidth();

const font = $derived(filtered ? NAME_FONT : FONT);

const arrowsRoom = $derived((paths.length - 1) * arrowRoom(font));

const widthOf = $derived((text: string) => {
	const name = splitFilePath(text).name;
	const folders = text.slice(0, text.length - name.length);

	return measureTextWidth(folders, font) + measureTextWidth(name, NAME_FONT);
});

const wholeRoom = $derived(
	paths.reduce((total, { text }) => total + widthOf(text), arrowsRoom),
);

const shown = $derived(dropFolders(paths, room.px - arrowsRoom, widthOf));
</script>

{#snippet leaf({ dropped, kept, positions }: ShownPath)}
	{@const name = splitFilePath(kept).name}
	{@const folders = kept.slice(0, kept.length - name.length)}
	{#if dropped || folders}
		<span class="text-text-muted"
			><ShortenedPath path={{ dropped, kept: folders, positions }} /></span
		>
	{/if}<span class:font-semibold={!filtered}
		><PathMatchText
			text={name}
			{positions}
			offset={dropped.length + folders.length}
		/></span
	>
{/snippet}

<span
	class="flex flex-1 items-baseline gap-1 min-w-0 overflow-hidden"
	style:width={wholeWidth(wholeRoom)}
	{@attach room.follow}
>
	{#each shown as path, at}
		{#if at < shown.length - 1}
			<span class="former truncate text-text-muted"
				><bdi><ShortenedPath {path} /></bdi></span
			>
			<span class="flex-none text-text-muted">→</span>{" "}
		{:else}
			<span class="cut-front" data-testid="path-full"
				>{@render leaf(path)}</span
			>
		{/if}
	{/each}
</span>

<style>
.former {
	flex: 1 1 0;
	min-width: 2ch;
	max-width: max-content;
}
</style>
