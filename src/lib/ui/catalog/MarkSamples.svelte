<script lang="ts" module>
const PARENTS = ["a1b2c3d", "e4f5a6b"];
</script>

<script lang="ts">
import ArrowDown from "@lucide/svelte/icons/arrow-down";
import ArrowUp from "@lucide/svelte/icons/arrow-up";
import Check from "@lucide/svelte/icons/check";
import Circle from "@lucide/svelte/icons/circle";
import GitBranch from "@lucide/svelte/icons/git-branch";
import GitBranchPlus from "@lucide/svelte/icons/git-branch-plus";
import Minus from "@lucide/svelte/icons/minus";
import Badge from "../Badge.svelte";
import Chip from "../Chip.svelte";
import Keycaps from "../Keycaps.svelte";
import Radio from "../Radio.svelte";
import StatusPill from "../StatusPill.svelte";
import Swatches from "../Swatches.svelte";

const SWATCHES = [
	{ value: "purple", name: "Purple", color: "var(--lane-3)" },
	{ value: "green", name: "Green", color: "var(--lane-4)" },
];
</script>

<section class="flex flex-col gap-3">
	<h2 data-catalog-text class="text-title font-semibold text-text-strong"
		>Chip</h2
	>
	<div class="flex items-center gap-2">
		<Chip><ArrowUp /><span data-catalog-text>c7d8e9f</span></Chip>
		{#each PARENTS as parent, index (parent)}
			<Chip tone={index === 0 ? "accent" : "neutral"}
				><ArrowDown /><span data-catalog-text>{parent}</span></Chip
			>
		{/each}
		<Chip variant="label"><span data-catalog-text>main</span></Chip>
		<Chip tone="warning"
			><GitBranchPlus /><span data-catalog-text>no branch</span></Chip
		>
		<span class="catalog-lane flex"
			><Chip tone="lane"
				><GitBranch /><span data-catalog-text>feature</span></Chip
			></span
		>
		<span class="catalog-lane flex"
			><Chip tone="lane" aria-expanded="false"
				><span data-catalog-text>work</span
				><span class="font-regular text-text-muted" data-catalog-text
					>2</span
				></Chip
			></span
		>
		<span class="catalog-lane flex"
			><Chip tone="lane-hollow"
				><span data-catalog-text>work</span
				><span class="font-regular text-text-muted" data-catalog-text
					>2</span
				></Chip
			></span
		>
	</div>
	<div class="flex w-dialog-min items-center gap-1">
		<Chip truncate
			><GitBranch />
			<span data-catalog-text
				>feature/a-branch-name-far-too-long-for-its-row</span
			></Chip
		>
		<Chip truncate><GitBranch /><span data-catalog-text>main</span></Chip>
		<span class="catalog-lane flex min-w-0"
			><Chip variant="label" tone="lane" truncate
				><span data-catalog-text
					>origin/a-label-far-too-long-for-its-row</span
				></Chip
			></span
		>
	</div>
</section>

<section class="flex flex-col gap-3">
	<h2 data-catalog-text class="text-title font-semibold text-text-strong"
		>StatusPill</h2
	>
	<div class="flex items-center gap-2">
		<StatusPill tone="done"
			><Check /><span data-catalog-text>Taken</span></StatusPill
		>
		<span class="catalog-lane flex"
			><StatusPill tone="lane"
				><Minus />
				<span data-catalog-text>1 of 2 lines</span></StatusPill
			></span
		>
		<StatusPill
			><Circle />
			<span data-catalog-text>Unresolved</span></StatusPill
		>
	</div>
</section>

<section class="flex flex-col gap-3">
	<h2 data-catalog-text class="text-title font-semibold text-text-strong"
		>Radio</h2
	>
	<div class="flex items-center gap-2">
		<Radio checked aria-label="Active review" />
		<Radio checked={false} aria-label="Make active" />
		<Radio variant="mark" checked />
		<Swatches
			label="Color"
			choices={SWATCHES}
			value="purple"
			onselect={() => {}}
		/>
	</div>
</section>

<section class="flex flex-col gap-3">
	<h2 data-catalog-text class="text-title font-semibold text-text-strong"
		>Badge</h2
	>
	<div class="flex items-center gap-2">
		<Badge><span data-catalog-text>a3f9c21</span></Badge>
		<Badge variant="label"><span data-catalog-text>FHT6H3B5</span></Badge>
		<Badge variant="label" tone="muted"
			><span data-catalog-text>12</span></Badge
		>
	</div>
</section>

<section class="flex flex-col gap-3">
	<h2 data-catalog-text class="text-title font-semibold text-text-strong"
		>Keycaps</h2
	>
	<div data-catalog-labels class="flex items-center gap-1">
		<Keycaps keys={["J"]} />
		<Keycaps keys={["⌘", "↵"]} />
	</div>
</section>

<style>
.catalog-lane {
	--lane: var(--lane-3);
}
</style>
