<script lang="ts">
import { ContentWidth } from "../../lib/content-width.svelte.js";
import { dropFolders } from "../../lib/files/drop-folders.js";
import { NAME_FONT, PATH_FONT } from "../../lib/files/label-room.js";
import { measureTextWidth } from "../../lib/text-measure.js";
import ShortenedPath from "./ShortenedPath.svelte";

interface Props {
	path: string;
	/** The letters a search matched. */
	positions?: readonly number[];
}

const { path, positions = [] }: Props = $props();

const room = new ContentWidth();

const font = $derived(positions.length > 0 ? NAME_FONT : PATH_FONT);

const shown = $derived(
	dropFolders([{ text: path, positions }], room.px, (text) =>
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
