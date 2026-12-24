<script lang="ts">
import {
	PILL_HEIGHT,
	PILL_PADDING_X,
} from "../../lib/graph/graph-constants.js";
import { laneColor } from "../../lib/graph/lanes.js";
import { REF_ICONS } from "../../lib/refs/ref-icons.js";
import type { RefPointer } from "../../lib/refs/ref-menu.js";
import { checksOut, refOfPill } from "../../lib/refs/shown-ref.js";
import type { OverlayRefPill } from "../../lib/types.js";
import HitArea from "../../lib/ui/HitArea.svelte";

interface Props {
	pill: OverlayRefPill;
	pointer: RefPointer;
	onenter: () => void;
	onleave: () => void;
}

const { pill, pointer, onenter, onleave }: Props = $props();

const color = $derived(laneColor(pill.colorIndex));
const fill = $derived(
	`color-mix(in oklch, ${color} 14%, var(--color-surface-raised))`,
);
const outline = $derived(
	`inset 0 0 0 1px color-mix(in oklch, ${color} 50%, transparent)`,
);
const ref = $derived(refOfPill(pill));
const RefIcon = $derived(REF_ICONS[pill.refType]);
</script>

<!-- The pill again, as wide as the name its column cut short. -->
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
		aria-label={pill.label}
		shape="pill"
		cursor={checksOut(ref) ? "pointer" : "context-menu"}
		oncontextmenu={(event) => pointer.openMenu(event, ref)}
		ondblclick={checksOut(ref)
			? (event: MouseEvent) => pointer.checkOut(event, ref)
			: undefined}
	>
		<span
			class="flex items-center gap-1 text-small font-medium whitespace-nowrap"
			style:font-weight={pill.isHead ? 700 : 500}
			style:color
			style:padding="0 {PILL_PADDING_X}px"
		>
			<RefIcon size={10} class="flex-shrink-0 opacity-90" />
			{pill.label}
		</span>
	</HitArea>
</div>
