<script lang="ts">
import { tick } from "svelte";
import type { LaneColor } from "../../lib/lane-color.js";
import type { StripElements } from "../../lib/tabs/strip-elements.js";
import type { TabStep } from "../../lib/tabs/tab-moves.js";
import type { TabGroup } from "../../lib/tabs/tab-strip.js";
import TabGroupEditor from "./TabGroupEditor.svelte";

interface Props {
	group: TabGroup;
	elements: StripElements;
	/** Changes whenever the group's chip may stand elsewhere than it did. */
	layout: string;
	onrename: (name: string) => void;
	onrecolor: (color: LaneColor) => void;
	canMove: (step: TabStep) => boolean;
	onmove: (step: TabStep) => void;
	onungroup: () => void;
	onclosegroup: () => void;
	onclose: () => void;
}

let {
	group,
	elements,
	layout,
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

/** Hangs the editor under its group's chip, inside the window. */
function underChip(node: HTMLElement) {
	void layout;
	const position = () => {
		const chip = elements.chip(group.id)?.getBoundingClientRect();
		if (chip === undefined) return;

		const widest = window.innerWidth - node.offsetWidth;
		node.style.left = `${Math.max(0, Math.min(chip.left, widest))}px`;
		node.style.top = `${chip.bottom}px`;
	};

	position();
	const watching = new AbortController();
	const until = { signal: watching.signal };
	elements.bar.addEventListener("scroll", position, until);
	window.addEventListener("resize", position, until);
	return () => watching.abort();
}

function close() {
	const returning = holdsFocus();
	const chip = elements.chip(group.id);
	onclose();
	if (!returning) return;

	if (chip && elements.isInView(chip)) chip.focus({ preventScroll: true });
	else elements.focusSelectedTab({ preventScroll: true });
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

<div class="fixed z-1000 pt-1" bind:this={popover} {@attach underChip}>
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
