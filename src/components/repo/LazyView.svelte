<script lang="ts" generics="View extends Component<never>">
import { type Component, type Snippet, tick, untrack } from "svelte";
import Button from "../../lib/ui/Button.svelte";
import CancelConfirm from "../../lib/ui/CancelConfirm.svelte";
import PaneMessage from "../../lib/ui/PaneMessage.svelte";

const {
	load,
	label,
	children,
	onready,
	oncancel,
	active = true,
}: {
	load: () => Promise<{ default: View }>;
	label: string;
	children: Snippet<[View]>;
	onready?: () => void;
	oncancel?: () => void;
	active?: boolean;
} = $props();
let pending = $state.raw(untrack(() => load()));

function retry() {
	pending = load();
}

$effect(() => {
	const request = pending;
	if (!active) return;

	let current = true;
	const ready = async () => {
		await tick();
		if (current) onready?.();
	};
	void request.then(ready, ready);

	return () => {
		current = false;
	};
});
</script>

{#snippet cancel()}
	<Button onclick={oncancel}>Cancel</Button>
{/snippet}

{#await pending}
	<PaneMessage tone="busy" actions={oncancel && cancel}>
		Opening {label}…
	</PaneMessage>
{:then view}
	{@render children(view.default)}
{:catch}
	<PaneMessage tone="fault">
		Could not load {label}.
		{#snippet actions()}
			{#if oncancel}
				<CancelConfirm
					cancel={{ onclick: oncancel }}
					confirm={{ label: "Retry", onclick: retry }}
				/>
			{:else}
				<Button onclick={retry}>Retry</Button>
			{/if}
		{/snippet}
	</PaneMessage>
{/await}
