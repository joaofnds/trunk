<script lang="ts">
import type { RefLabel } from "../../lib/command-replies.js";
import { laneColor } from "../../lib/graph/lanes.js";
import { REF_ICONS } from "../../lib/refs/ref-icons.js";
import type { RefPointer } from "../../lib/refs/ref-menu.js";
import { checksOut, refOfLabel } from "../../lib/refs/shown-ref.js";
import HitArea from "../../lib/ui/HitArea.svelte";
import Popover from "../../lib/ui/Popover.svelte";

interface Props {
	refs: readonly RefLabel[];
	pointer: RefPointer;
	onenter: () => void;
	onleave: () => void;
}

const { refs, pointer, onenter, onleave }: Props = $props();
</script>

<!-- Every ref of a commit whose pill has room for one. -->
<Popover
	role="menu"
	tabindex={-1}
	aria-label="Refs on this commit"
	onfocusin={pointer.onfocus}
	onmouseenter={onenter}
	onmouseleave={onleave}
>
	<div class="px-2">
		{#each refs as label}
			{@const ref = refOfLabel(label)}
			{@const RefIcon = REF_ICONS[ref.refType]}
			<div
				class="rounded text-small font-medium whitespace-nowrap hover:bg-hover -mx-1 h-target"
				style:color={laneColor(label.color_index)}
			>
				<HitArea
					role="menuitem"
					aria-label={ref.shown}
					shape="row"
					cursor={checksOut(ref) ? "pointer" : "context-menu"}
					oncontextmenu={(event) => pointer.openMenu(event, ref)}
					ondblclick={checksOut(ref)
						? (event: MouseEvent) => pointer.checkOut(event, ref)
						: undefined}
				>
					<span class="flex items-center gap-1 px-1">
						<RefIcon size={10} class="flex-shrink-0 opacity-85" />
						{ref.shown}
					</span>
				</HitArea>
			</div>
		{/each}
	</div>
</Popover>
