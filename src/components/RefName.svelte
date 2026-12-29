<script lang="ts">
import { ContentWidth } from "../lib/content-width.svelte.js";
import { cutName } from "../lib/files/cut-names.js";
import {
	measureTextWidth,
	type TextFont,
	wholeWidth,
} from "../lib/text-measure.js";
import CutName from "./files/CutName.svelte";

interface Props {
	name: string;
	/** The font of what is around it. */
	font: TextFont;
}

const { name, font }: Props = $props();

const room = new ContentWidth();

const cut = $derived(cutName(name, room.px, font));
</script>

<span
	class="block min-w-0 max-w-full overflow-hidden whitespace-nowrap"
	style:width={wholeWidth(measureTextWidth(name, font))}
	{@attach room.follow}
>
	<CutName {cut} positions={[]} nameStart={0} />
</span>
