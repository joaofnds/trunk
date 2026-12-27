<script lang="ts" module>
import { type LaneColor, laneColor } from "../../lib/lane-color.js";

const COLORS: readonly { value: LaneColor; name: string }[] = [
	{ value: 0, name: "Blue" },
	{ value: 1, name: "Orange" },
	{ value: 2, name: "Pink" },
	{ value: 3, name: "Purple" },
	{ value: 4, name: "Green" },
	{ value: 5, name: "Cyan" },
	{ value: 6, name: "Teal" },
	{ value: 7, name: "Grey" },
];

const SWATCHES = COLORS.map((swatch) => ({
	...swatch,
	color: laneColor(swatch.value),
}));
</script>

<script lang="ts">
import type { TabStep } from "../../lib/tabs/tab-moves.js";
import type { TabGroup } from "../../lib/tabs/tab-strip.js";
import Button from "../../lib/ui/Button.svelte";
import { dismissible } from "../../lib/ui/dismissible.js";
import Popover from "../../lib/ui/Popover.svelte";
import Swatches from "../../lib/ui/Swatches.svelte";
import TextField from "../../lib/ui/TextField.svelte";

interface Props {
	group: TabGroup;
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
	onrename,
	onrecolor,
	canMove,
	onmove,
	onungroup,
	onclosegroup,
	onclose,
}: Props = $props();

let nameField: HTMLInputElement | null = $state(null);

$effect(() => {
	nameField?.focus();
	nameField?.select();
});

function closeOnEnter(event: KeyboardEvent) {
	if (event.key !== "Enter") return;

	event.preventDefault();
	onclose();
}
</script>

<Popover
	variant="panel"
	role="dialog"
	aria-label="Edit group"
	{@attach dismissible(onclose)}
>
	<TextField
		size="sm"
		aria-label="Group name"
		placeholder="Name this group"
		value={group.name}
		bind:ref={nameField}
		oninput={(event) => onrename(event.currentTarget.value)}
		onkeydown={closeOnEnter}
	/>
	<Swatches
		label="Color"
		choices={SWATCHES}
		value={group.color}
		onselect={onrecolor}
	/>
	<div class="flex gap-2">
		<Button size="sm" disabled={!canMove(-1)} onclick={() => onmove(-1)}
			>Move Left</Button
		>
		<Button size="sm" disabled={!canMove(1)} onclick={() => onmove(1)}
			>Move Right</Button
		>
	</div>
	<div class="flex gap-2">
		<Button size="sm" onclick={onungroup}>Ungroup</Button>
		<Button size="sm" onclick={onclosegroup}>Close Group</Button>
	</div>
</Popover>
