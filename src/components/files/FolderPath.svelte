<script lang="ts">
import { ContentWidth } from "../../lib/content-width.svelte.js";
import { dropFolders } from "../../lib/files/drop-folders.js";
import { NAME_FONT, PATH_FONT } from "../../lib/files/label-room.js";
import { measureTextWidth } from "../../lib/text-measure.js";
import ShortenedPath from "./ShortenedPath.svelte";

interface Props {
	path: string;
	matchedPositions?: readonly number[];
}

const { path, matchedPositions = [] }: Props = $props();

const room = new ContentWidth();

const font = $derived(matchedPositions.length > 0 ? NAME_FONT : PATH_FONT);

const shown = $derived(
	dropFolders([{ text: path, matchedPositions }], room.px, (text) =>
		measureTextWidth(text, font),
	),
);
</script>

<span
	class="cut-front block text-callout text-text-muted"
	{@attach room.follow}
>
	{#each shown as shortened}
		<ShortenedPath path={shortened} />
	{/each}
</span>
