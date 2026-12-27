<script lang="ts">
import {
	PILL_HEIGHT,
	PILL_PADDING_X,
} from "../../lib/graph/graph-constants.js";
import type { OverlayRefPill } from "../../lib/graph/ref-pill-data.js";
import { laneColor } from "../../lib/lane-color.js";
import { REF_ICONS } from "../../lib/refs/ref-icons.js";
import type { RefPointer } from "../../lib/refs/ref-menu.js";
import { checksOut, refOfLabel } from "../../lib/refs/shown-ref.js";
import HitArea from "../../lib/ui/HitArea.svelte";

interface Props {
	pill: OverlayRefPill;
	pointer: RefPointer;
	onenter: () => void;
	onleave: () => void;
}

const { pill, pointer, onenter, onleave }: Props = $props();

const ref = $derived(refOfLabel(pill.primary));
const color = $derived(laneColor(pill.primary.color_index));
const fill = $derived(
	`color-mix(in oklch, ${color} 14%, var(--color-surface-raised))`,
);
const outline = $derived(
	`inset 0 0 0 1px color-mix(in oklch, ${color} 50%, transparent)`,
);
const RefIcon = $derived(REF_ICONS[ref.refType]);
</script>

<div
	role="menu"
	tabindex="-1"
	aria-label="Full name of this ref"
	class="rounded-full flex items-center"
	style:height="{PILL_HEIGHT}px"
	style:background={fill}
	style:box-shadow={outline}
	onfocusin={pointer.onfocus}
	onmouseenter={onenter}
	onmouseleave={onleave}
>
	<HitArea
		role="menuitem"
		aria-label={ref.shown}
		shape="pill"
		cursor={checksOut(ref) ? "pointer" : "context-menu"}
		oncontextmenu={(event) => pointer.openMenu(event, ref)}
		ondblclick={checksOut(ref)
			? (event: MouseEvent) => pointer.checkOut(event, ref)
			: undefined}
	>
		<span
			class={[
				"flex items-center gap-1 text-small whitespace-nowrap",
				ref.isHead ? "font-semibold" : "font-medium",
			]}
			style:color
			style:padding="0 {PILL_PADDING_X}px"
		>
			<RefIcon size={10} class="flex-shrink-0 opacity-90" />
			{ref.shown}
		</span>
	</HitArea>
</div>
