<script lang="ts">
import { tick } from "svelte";
import type { LaneColor } from "../../lib/lane-color.js";
import type { StripElements } from "../../lib/tabs/strip-elements.js";
import type { TabStep } from "../../lib/tabs/tab-moves.js";
import type { TabGroup } from "../../lib/tabs/tab-strip.js";
import { hangsFrom } from "../../lib/ui/hangs-from.js";
import TabGroupEditor from "./TabGroupEditor.svelte";

interface Props {
	group: TabGroup;
	elements: StripElements;
	/** Changes whenever the group's chip may stand elsewhere than it did. */
	chipPlaceKey: string;
	onrename: (name: string) => void;
	onrecolor: (color: LaneColor) => void;
	canMove: (step: TabStep) => boolean;
	onmove: (step: TabStep) => void;
	onungroup: () => void;
	onclosegroup: () => void;
	onclose: () => void;
}

const {
	group,
	elements,
	chipPlaceKey,
	onrename,
	onrecolor,
	canMove,
	onmove,
	onungroup,
	onclosegroup,
	onclose,
}: Props = $props();

let popover: HTMLElement;

function holdsFocus(): boolean {
	return popover.contains(document.activeElement);
}

function chip(): HTMLElement | null {
	void chipPlaceKey;

	return elements.chip(group.id);
}

function close() {
	const returning = holdsFocus();
	const opener = chip();
	onclose();
	if (!returning) return;

	if (opener && elements.isInView(opener)) {
		opener.focus({ preventScroll: true });
		return;
	}

	elements.focusSelectedTab({ preventScroll: true });
}

/** Takes away the chip the focus would go back to, so it goes to the selected
 *  tab, the strip's own keyboard stop. */
function ungroup() {
	const returning = holdsFocus();
	onungroup();
	onclose();

	if (returning) elements.focusSelectedTab();
}

/** Takes away the group's tabs, the selected one among them, so the focus goes
 *  to the tab selected once they are gone. */
async function closeGroup() {
	const returning = holdsFocus();
	onclosegroup();
	onclose();

	await tick();
	if (returning) elements.focusSelectedTab();
}
</script>

<div
	class="fixed z-popover flex flex-col pt-1"
	bind:this={popover}
	{@attach hangsFrom(chip)}
>
	<TabGroupEditor
		{group}
		{onrename}
		{onrecolor}
		{canMove}
		{onmove}
		onungroup={ungroup}
		onclosegroup={closeGroup}
		onclose={close}
	/>
</div>
