<script lang="ts" module>
import { inputMethodTakes } from "../../lib/keyboard.js";
import type { LaneColor } from "../../lib/lane-color.js";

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
import Popover from "../../lib/ui/Popover.svelte";
import Radio from "../../lib/ui/Radio.svelte";
import TextField from "../../lib/ui/TextField.svelte";

interface Props {
	group: TabGroup;
	onrename: (name: string) => void;
	onrecolor: (color: LaneColor) => void;
	/** Whether the strip has a place for the group one step that way. */
	canMove: (step: TabStep) => boolean;
	onmove: (step: TabStep) => void;
	onungroup: () => void;
	/** Closes the group's tabs and keeps the group to reopen. */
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

let editor: HTMLElement | undefined = $state();
let nameField: HTMLInputElement | null = $state(null);

$effect(() => {
	nameField?.focus();
	nameField?.select();
});

function closeOnOutsidePress(event: PointerEvent) {
	if (event.target instanceof Node && editor?.contains(event.target)) return;

	onclose();
}

function closeOnEscape(event: KeyboardEvent) {
	if (event.key !== "Escape" || inputMethodTakes(event)) return;

	event.preventDefault();
	event.stopPropagation();
	onclose();
}

function closeOnEnter(event: KeyboardEvent) {
	if (event.key !== "Enter") return;

	event.preventDefault();
	onclose();
}
</script>

<svelte:window
	onpointerdowncapture={closeOnOutsidePress}
	onkeydowncapture={closeOnEscape}
/>

<!-- Opens from a tab group's chip, to name the group, color it, move it, ungroup
	it and close it. -->
<div class="contents" bind:this={editor}>
	<Popover variant="panel" role="dialog" aria-label="Edit group">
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
				<span class="flex" style:--lane="var(--lane-{swatch.color})">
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
</div>
