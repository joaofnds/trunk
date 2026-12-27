<script lang="ts">
import { tick } from "svelte";
import LinkButton from "./LinkButton.svelte";

interface Props {
	open: boolean;
	readonly more?: string;
	readonly less?: string;
}

let {
	open = $bindable(),
	more = "Show more",
	less = "Show less",
}: Props = $props();

async function toggle(control: HTMLElement) {
	open = !open;
	if (open) return;

	// Cutting drops the text above the reader, so the control comes back into
	// view to keep their place.
	await tick();
	control.scrollIntoView({ block: "nearest" });
}
</script>

<div class="text-small">
	<LinkButton
		tone="accent"
		aria-expanded={open}
		onclick={(event) => toggle(event.currentTarget)}
		>{open ? less : more}</LinkButton
	>
</div>
