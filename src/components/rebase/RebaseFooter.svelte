<script lang="ts">
import CancelConfirm from "../../lib/ui/CancelConfirm.svelte";
import KeyLegend from "../../lib/ui/KeyLegend.svelte";

interface Props {
	ready: boolean;
	running: boolean;
	oncancel: () => void;
	onstart: () => void;
}

const { ready, running, oncancel, onstart }: Props = $props();

const SHORTCUTS = [
	{ keys: ["P"], action: "Pick" },
	{ keys: ["S"], action: "Squash" },
	{ keys: ["R"], action: "Reword" },
	{ keys: ["D"], action: "Drop" },
	{ keys: ["⇧", "↑"], action: "Move Up" },
	{ keys: ["⇧", "↓"], action: "Move Down" },
];
</script>

<div
	class="flex shrink-0 items-center justify-between border-t border-border bg-surface p-2"
>
	<KeyLegend shortcuts={SHORTCUTS} />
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
