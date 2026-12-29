<script lang="ts">
import ChevronDown from "@lucide/svelte/icons/chevron-down";
import ChevronUp from "@lucide/svelte/icons/chevron-up";
import Search from "@lucide/svelte/icons/search";
import X from "@lucide/svelte/icons/x";
import type { Finder } from "../lib/finder.js";
import Button from "../lib/ui/Button.svelte";
import Popover from "../lib/ui/Popover.svelte";
import TextField from "../lib/ui/TextField.svelte";

interface Props {
	finder: Finder;
	placeholder: string;
	placement: "inline" | "floating";
	onclose: () => void;
}

const { finder, placeholder, placement, onclose }: Props = $props();

const count = $derived.by(() => {
	if (finder.text === "" || finder.searching) return "";

	return finder.total > 0
		? `${finder.index + 1} of ${finder.total}`
		: "0 matches";
});

function handleKeydown(event: KeyboardEvent) {
	if (event.defaultPrevented) return;

	if (event.key === "Escape") {
		event.preventDefault();
		onclose();
	} else if (event.target !== input) {
		return;
	} else if (event.key === "Enter" && event.shiftKey) {
		event.preventDefault();
		finder.step(-1);
	} else if (event.key === "Enter") {
		event.preventDefault();
		finder.step(1);
	}
}

let input = $state<HTMLInputElement | null>(null);
let bar: HTMLElement;
let atBottom = $state(false);

export function avoidCovering(mark: HTMLElement, clip: Element | null) {
	const bounds = bar.getBoundingClientRect();
	const visible = clip?.getBoundingClientRect() ?? bounds;
	if (
		Array.from(mark.getClientRects()).some(
			(rect) =>
				Math.max(rect.left, visible.left, bounds.left) <
					Math.min(rect.right, visible.right, bounds.right) &&
				rect.top < bounds.bottom &&
				rect.bottom > bounds.top,
		)
	) {
		atBottom = !atBottom;
	}
}

export function focusQuery() {
	input?.focus();
	input?.select();
}

function autofocus(node: HTMLElement) {
	node.focus();
}
</script>

{#snippet controls()}
	<label
		class="query-field min-w-0 flex-1 flex items-center gap-2 cursor-text text-body text-text-strong"
	>
		<Search size={14} aria-hidden="true" class="shrink-0 text-text-muted" />
		<TextField
			variant="bare"
			{placeholder}
			aria-label={placeholder}
			bind:ref={input}
			{@attach autofocus}
			bind:value={() => finder.text, (typed) => finder.lookFor(typed ?? "")}
			onkeydown={handleKeydown}
		/>
	</label>

	<div class="ml-auto flex items-center gap-1">
		<span
			aria-live="polite"
			class={count
				? "mx-1 shrink-0 text-small tabular-nums text-text-muted whitespace-nowrap"
				: "sr-only"}
			>{count}</span
		>

		<div class="flex gap-1 me-1">
			<Button
				icon
				size="base"
				variant="ghost"
				aria-label="Previous match"
				onkeydown={handleKeydown}
				tooltip="Previous match (Shift+Enter)"
				disabled={finder.total === 0}
				onclick={() => finder.step(-1)}
			>
				<ChevronUp />
			</Button>

			<Button
				icon
				size="base"
				variant="ghost"
				aria-label="Next match"
				onkeydown={handleKeydown}
				tooltip="Next match (Enter)"
				disabled={finder.total === 0}
				onclick={() => finder.step(1)}
			>
				<ChevronDown />
			</Button>
		</div>

		<Button
			icon
			size="base"
			variant="ghost"
			aria-label="Close search"
			onkeydown={handleKeydown}
			tooltip="Close search (Esc)"
			onclick={onclose}
		>
			<X />
		</Button>
	</div>
{/snippet}

<search
	bind:this={bar}
	class={placement === "inline"
		? "inline-finder flex flex-wrap items-center gap-1 border-b border-border bg-surface py-1 pl-3 pr-1"
		: ["floating absolute right-2 z-pane", atBottom ? "bottom-2" : "top-2"]}
>
	{#if placement === "inline"}
		{@render controls()}
	{:else}
		<Popover variant="bar">
			<div class="flex min-w-0 flex-1 items-center gap-1 py-1 pl-3 pr-1">
				{@render controls()}
			</div>
		</Popover>
	{/if}
</search>

<style>
.inline-finder:has(:global(input:focus)) {
	border-color: var(--color-border-control);
}

.inline-finder .query-field {
	flex-basis: 16ch;
}

.floating {
	width: calc(84 * var(--u));
	max-width: calc(100% - 2 * var(--space-2));
}
</style>
