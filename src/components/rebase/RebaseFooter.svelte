<script lang="ts">
import Button from "../../lib/ui/Button.svelte";
import Keycap from "../../lib/ui/Keycap.svelte";

interface Props {
	/** Whether the plan is one git can run, with no message still being written. */
	ready: boolean;
	/** Whether git is running it. */
	running: boolean;
	oncancel: () => void;
	onstart: () => void;
}

const { ready, running, oncancel, onstart }: Props = $props();

const SHORTCUTS = [
	["P", "Pick"],
	["S", "Squash"],
	["R", "Reword"],
	["D", "Drop"],
	["Shift+↑", "Move Up"],
	["Shift+↓", "Move Down"],
] as const;
</script>

<div
	class="flex shrink-0 items-center justify-between border-t border-border bg-surface px-3 py-2"
>
	<ul
		class="flex flex-wrap items-center gap-x-2 gap-y-1 text-small text-text-muted"
		aria-label="Keyboard shortcuts"
	>
		{#each SHORTCUTS as [key, action] (key)}
			<li class="inline-flex items-center gap-1 whitespace-nowrap">
				<Keycap>{key}</Keycap>{action}
			</li>
		{/each}
	</ul>
	<div class="flex items-center gap-2">
		<Button
			size="sm"
			aria-label="Cancel rebase preview"
			disabled={running}
			onclick={oncancel}
			>Cancel</Button
		>
		<Button
			size="sm"
			variant="success"
			disabled={!ready}
			busy={running}
			onclick={onstart}
			>Start Rebase</Button
		>
	</div>
</div>
