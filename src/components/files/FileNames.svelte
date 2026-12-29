<script lang="ts">
import { ContentWidth } from "../../lib/content-width.svelte.js";
import { cutNames } from "../../lib/files/cut-names.js";
import type { MarkedPath } from "../../lib/files/drop-folders.js";
import { splitFilePath } from "../../lib/files/file-path.js";
import { arrowRoom, NAME_FONT, PATH_FONT } from "../../lib/files/label-room.js";
import { measureTextWidth, wholeWidth } from "../../lib/text-measure.js";
import CutName from "./CutName.svelte";

interface Props {
	/** The path whose name to show, after the one the file had before where it was
	 *  renamed. */
	paths: readonly MarkedPath[];
	filtered: boolean;
}

const { paths, filtered }: Props = $props();

const room = new ContentWidth();

const formerFont = $derived(filtered ? NAME_FONT : PATH_FONT);

const names = $derived(
	paths.map(({ text, matchedPositions }, at) => {
		const name = splitFilePath(text).name;

		return {
			text: name,
			font: at === paths.length - 1 ? NAME_FONT : formerFont,
			matchedPositions,
			offset: text.length - name.length,
		};
	}),
);

const arrowsRoom = $derived((names.length - 1) * arrowRoom(formerFont));

const wholeRoom = $derived(
	names.reduce(
		(total, { text, font }) => total + measureTextWidth(text, font),
		arrowsRoom,
	),
);

const shown = $derived(cutNames(names, room.px - arrowsRoom));
</script>

<span
	class="flex items-baseline gap-1 min-w-0 overflow-hidden whitespace-nowrap"
	style:width={wholeWidth(wholeRoom)}
	{@attach room.follow}
>
	{#each shown as { cut, matchedPositions, offset }, at}
		{@const former = at < shown.length - 1}
		{#if at > 0}
			{" "}<span class="text-text-muted">→</span>{" "}
		{/if}<span
			class={{
				"text-text-muted": former,
				"font-semibold": !former && !filtered,
			}}
			data-testid={former ? undefined : "path-leaf"}
			><CutName {cut} positions={matchedPositions} nameStart={offset} /></span
		>
	{/each}
</span>
