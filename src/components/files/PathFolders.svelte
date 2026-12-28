<script lang="ts" module>
import type { TextFont } from "../../lib/text-measure.js";

const FONT: TextFont = { family: "sans", weight: "regular", step: "small" };
const FILTERED_FONT: TextFont = { ...FONT, weight: "semibold" };

/** How many letters a cut folder keeps. */
const FEWEST_LETTERS = 5;
</script>

<script lang="ts">
import { ContentWidth } from "../../lib/content-width.svelte.js";
import { dropFolders, type MarkedPath } from "../../lib/files/drop-folders.js";
import { arrowRoom, wholeWidth, wordRoom } from "../../lib/files/label-room.js";
import { measureTextWidth } from "../../lib/text-measure.js";
import ShortenedPath from "./ShortenedPath.svelte";

interface Props {
	/** The folder of a file, after the one it came from where it moved. */
	folders: readonly MarkedPath[];
	/** Whether the only folder is the one the file came from. */
	origin: boolean;
	filtered: boolean;
	besideAction: boolean;
}

const { folders, origin, filtered, besideAction }: Props = $props();

const room = new ContentWidth();

const font = $derived(filtered ? FILTERED_FONT : FONT);

const wordsRoom = $derived(
	(origin ? wordRoom("from", font) : 0) +
		(folders.length - 1) * arrowRoom(font),
);

const widthOf = $derived((text: string) => measureTextWidth(text, font));

const wholeRoom = $derived(
	folders.reduce((total, { text }) => total + widthOf(text), wordsRoom),
);

const shown = $derived(dropFolders(folders, room.px - wordsRoom, widthOf));

/** How many letters must fit beside the name for the folders to show, with "from"
 *  and the arrow taking about as much as the letters added for them. */
const lettersToShow = $derived(
	folders.reduce(
		(total, { text }) => total + Math.min(text.length, FEWEST_LETTERS),
		0,
	) +
		(origin ? 5 : 0) +
		(folders.length - 1) * 3,
);
</script>

<span
	class={[
		"box-content flex flex-1 items-baseline gap-1 overflow-hidden text-small text-text-muted",
		besideAction && "beside-action",
	]}
	style:width={wholeWidth(wholeRoom)}
	style:min-width="{lettersToShow}ch"
	{@attach room.follow}
>
	{#if origin}
		<span class="flex-none">from</span>{" "}
	{/if}{#each shown as path, at}
		{@const cuts = path.kept.length > FEWEST_LETTERS}
		{#if at > 0}
			{" "}<span class="flex-none">→</span>{" "}
		{/if}<span
			class="cut-front {cuts ? "flex-1 max-w-max" : "flex-none"}"
			style:min-width={cuts ? `${FEWEST_LETTERS}ch` : null}
			data-testid="path-directory"
			><ShortenedPath {path} /></span
		>
	{/each}
</span>

<style>
/* The room a stage button takes from the row, left free until it does. */
.beside-action {
	padding-right: calc(var(--target-min) + var(--space-2));
}
:global(.group:is(:hover, :focus-within)) .beside-action {
	padding-right: 0;
}
</style>
