<script lang="ts">
import CancelConfirm from "../../lib/ui/CancelConfirm.svelte";
import Keycaps from "../../lib/ui/Keycaps.svelte";

interface Props {
	ready: boolean;
	running: boolean;
	oncancel: () => void;
	onstart: () => void;
}

const { ready, running, oncancel, onstart }: Props = $props();

const SHORTCUTS = [
	[["P"], "Pick"],
	[["S"], "Squash"],
	[["R"], "Reword"],
	[["D"], "Drop"],
	[["⇧", "↑"], "Move Up"],
	[["⇧", "↓"], "Move Down"],
] as const;
</script>

<div
	class="flex shrink-0 items-center justify-between border-t border-border bg-surface px-3 py-2"
>
	<ul
		class="flex flex-wrap items-center gap-x-2 gap-y-1 text-small text-text-muted"
		aria-label="Keyboard shortcuts"
	>
		{#each SHORTCUTS as [keys, action] (action)}
			<li class="inline-flex items-center gap-1 whitespace-nowrap">
				<Keycaps {keys} />{action}
			</li>
		{/each}
	</ul>
	<CancelConfirm
		size="sm"
		cancel={{
			"aria-label": "Cancel rebase preview",
			disabled: running,
			onclick: oncancel,
		}}
		confirm={{
			label: "Start Rebase",
			tone: "success",
			disabled: !ready,
			busy: running,
			onclick: onstart,
		}}
	/>
</div>
