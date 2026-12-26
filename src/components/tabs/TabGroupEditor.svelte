<script lang="ts" module>
import { type LaneColor, laneColor } from "../../lib/lane-color.js";

const SWATCHES: readonly { color: LaneColor; name: string }[] = [
	{ color: 0, name: "Blue" },
	{ color: 1, name: "Orange" },
	{ color: 2, name: "Pink" },
	{ color: 3, name: "Purple" },
	{ color: 4, name: "Green" },
	{ color: 5, name: "Cyan" },
	{ color: 6, name: "Teal" },
	{ color: 7, name: "Grey" },
];
</script>

<script lang="ts">
import type { TabStep } from "../../lib/tabs/tab-moves.js";
import type { TabGroup } from "../../lib/tabs/tab-strip.js";
import Button from "../../lib/ui/Button.svelte";
import { dismissible } from "../../lib/ui/dismissible.js";
import Popover from "../../lib/ui/Popover.svelte";
import Radio from "../../lib/ui/Radio.svelte";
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

let {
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
	<fieldset class="flex gap-2 m-0 p-0 border-0" aria-label="Color">
		{#each SWATCHES as swatch (swatch.color)}
			<span class="flex" style:--lane={laneColor(swatch.color)}>
				<Radio
					variant="swatch"
					checked={group.color === swatch.color}
					aria-label={swatch.name}
					onclick={() => onrecolor(swatch.color)}
				/>
			</span>
		{/each}
	</fieldset>
	<!-- Kept focusable at the strip's end, so a key can step the group back. -->
	<div class="flex gap-2">
		<Button
			size="sm"
			tabindex={0}
			aria-disabled={!canMove(-1)}
			onclick={() => onmove(-1)}
			>Move Left</Button
		>
		<Button
			size="sm"
			tabindex={0}
			aria-disabled={!canMove(1)}
			onclick={() => onmove(1)}
			>Move Right</Button
		>
	</div>
	<div class="flex gap-2">
		<Button size="sm" onclick={onungroup}>Ungroup</Button>
		<Button size="sm" onclick={onclosegroup}>Close Group</Button>
	</div>
</Popover>
