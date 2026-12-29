<script lang="ts" module>
import type { ButtonSize, ButtonVariant } from "../Button.svelte";
import type { RowActionTone } from "../RowAction.svelte";

const VARIANTS: readonly ButtonVariant[] = [
	"primary",
	"secondary",
	"ghost",
	"accent",
	"danger",
	"success",
	"warning",
	"incoming",
];
const SIZES: readonly ButtonSize[] = ["xs", "sm", "base", "md", "lg"];
const TONES: readonly RowActionTone[] = [
	"subtle",
	"muted",
	"text",
	"success",
	"warning",
	"danger",
	"destructive",
];
</script>

<script lang="ts">
import Check from "@lucide/svelte/icons/check";
import ChevronDown from "@lucide/svelte/icons/chevron-down";
import Eye from "@lucide/svelte/icons/eye";
import Plus from "@lucide/svelte/icons/plus";
import X from "@lucide/svelte/icons/x";
import Button from "../Button.svelte";
import ButtonGroup from "../ButtonGroup.svelte";
import LinkButton from "../LinkButton.svelte";
import RowAction from "../RowAction.svelte";
</script>

<section class="flex flex-col gap-3">
	<h2 data-catalog-text class="text-title font-semibold text-text-strong"
		>Button</h2
	>
	<ul class="flex flex-col gap-3">
		{#each VARIANTS as variant (variant)}
			<li class="flex items-center gap-4">
				{#each SIZES as size (size)}
					<Button {variant} {size}
						><span data-catalog-text>{variant} {size}</span></Button
					>
				{/each}
				<Button {variant} icon aria-label="Done"><Check /></Button>
				<Button {variant} icon size="xs" aria-label="Close"><X /></Button>
				<Button {variant} disabled
					><span data-catalog-text>Disabled</span></Button
				>
				<Button {variant} aria-pressed="true"
					><span data-catalog-text>Pressed</span></Button
				>
				<Button {variant} busy>Busy</Button>
				<Button {variant} icon busy aria-label="Pushing"><Check /></Button>
				<Button {variant} held><span data-catalog-text>Held</span></Button>
			</li>
		{/each}
	</ul>
</section>

<section class="flex flex-col gap-3">
	<h2 data-catalog-text class="text-title font-semibold text-text-strong"
		>ButtonGroup</h2
	>
	<div class="flex items-center gap-4">
		<ButtonGroup>
			<Button joined><span data-catalog-text>Pull</span></Button>
			<Button joined icon size="sm" variant="ghost" aria-label="Pull options"
				><ChevronDown /></Button
			>
		</ButtonGroup>
		<ButtonGroup>
			<Button joined variant="ghost"
				><span data-catalog-text>All Threads</span></Button
			>
			<Button joined icon aria-pressed="true" aria-label="Hide review threads"
				><Check /></Button
			>
		</ButtonGroup>
		<ButtonGroup>
			<Button joined variant="accent"
				><span data-catalog-text>Take Current</span></Button
			>
			<Button joined><span data-catalog-text>Take Both</span></Button>
			<Button joined variant="incoming"
				><span data-catalog-text>Take Incoming</span></Button
			>
		</ButtonGroup>
	</div>
	<div class="flex items-center gap-4">
		{#each SIZES as size (size)}
			<ButtonGroup {size}>
				<Button joined {size} aria-pressed="true"
					><span data-catalog-text>All</span></Button
				>
				<Button joined {size}><span data-catalog-text>{size}</span></Button>
			</ButtonGroup>
		{/each}
	</div>
</section>

<section class="flex flex-col gap-3">
	<h2 data-catalog-text class="text-title font-semibold text-text-strong"
		>LinkButton</h2
	>
	<div class="flex items-center gap-2 text-body font-semibold">
		<LinkButton mono><span data-catalog-text>a1b2c3d</span></LinkButton>
		<LinkButton
			><span data-catalog-text
				>fix the thing the summary names</span
			></LinkButton
		>
	</div>
	<div class="flex items-center gap-2 text-small">
		<LinkButton tone="muted" mono
			><span data-catalog-text>r-12</span></LinkButton
		>
		<LinkButton tone="muted"
			><span data-catalog-text
				>src/lib/ui/LinkButton.svelte:L1-L9</span
			></LinkButton
		>
	</div>
	<div class="flex items-center gap-4 text-callout">
		<LinkButton tone="accent"
			><span data-catalog-text>Clear text filter</span></LinkButton
		>
		<LinkButton tone="muted"><span data-catalog-text>Edit</span></LinkButton>
		<LinkButton tone="danger"><span data-catalog-text>Delete</span></LinkButton>
	</div>
</section>

<section class="flex flex-col gap-3">
	<h2 data-catalog-text class="text-title font-semibold text-text-strong"
		>RowAction</h2
	>
	<ul class="flex flex-col gap-2">
		{#each TONES as tone (tone)}
			<li class="flex items-center gap-4">
				<RowAction {tone} aria-label="Hide {tone}"><Eye /></RowAction>
				<RowAction {tone} size="compact" aria-label="Stage {tone}"
					><Plus /></RowAction
				>
				<span data-catalog-text class="text-caption text-text-muted"
					>{tone}</span
				>
			</li>
		{/each}
	</ul>
</section>
