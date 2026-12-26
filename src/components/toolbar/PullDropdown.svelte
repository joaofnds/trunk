<script lang="ts">
import ArrowDown from "@lucide/svelte/icons/arrow-down";
import ChevronDown from "@lucide/svelte/icons/chevron-down";
import { type MenuGroup, popupMenu } from "../../lib/native-menu.js";
import { autofetchSummary } from "../../lib/remote/autofetch-status.js";
import type { RemoteState } from "../../lib/remote/remote-state.svelte.js";
import Button from "../../lib/ui/Button.svelte";
import ButtonGroup from "../../lib/ui/ButtonGroup.svelte";

interface Props {
	repoPath: string;
	disabled: boolean;
	remoteState: RemoteState;
	onpull: () => void;
}

let { repoPath, disabled, remoteState, onpull }: Props = $props();
const statusId = $props.id();
const fetchStatus = $derived(autofetchSummary(remoteState.autofetch));
const pulling = $derived(
	remoteState.running === "pull" || remoteState.running === "fetch",
);
const pullTooltip = $derived.by(() => {
	if (!pulling) return fetchStatus;

	return remoteState.running === "fetch" ? "Fetching…" : "Pulling…";
});

const options: MenuGroup = [
	{
		text: "Fetch",
		action: () =>
			remoteState.run("git_fetch", { path: repoPath }, "Fetched successfully"),
	},
	{
		text: "Fast-forward if possible",
		action: () =>
			remoteState.run(
				"git_pull",
				{ path: repoPath, strategy: "ff" },
				"Pulled successfully",
			),
	},
	{
		text: "Fast-forward only",
		action: () =>
			remoteState.run(
				"git_pull",
				{ path: repoPath, strategy: "ff-only" },
				"Pulled successfully",
			),
	},
	{
		text: "Pull (rebase)",
		action: () =>
			remoteState.run(
				"git_pull",
				{ path: repoPath, strategy: "rebase" },
				"Pulled successfully (rebase)",
			),
	},
];

function openOptions(event: MouseEvent & { currentTarget: HTMLElement }) {
	void popupMenu([options], event.currentTarget.getBoundingClientRect());
}
</script>

<ButtonGroup>
	<Button
		icon
		joined
		busy={pulling}
		disabled={disabled && !pulling}
		onclick={onpull}
		aria-label="Pull"
		aria-describedby={remoteState.autofetch ? statusId : undefined}
		tooltip={pullTooltip}
	>
		<ArrowDown size={14} />
	</Button>
	<Button
		icon
		joined
		size="sm"
		variant="ghost"
		{disabled}
		onclick={openOptions}
		aria-label="Pull options"
		aria-haspopup="menu"
		tooltip="Pull options"
	>
		<ChevronDown size={12} />
	</Button>
</ButtonGroup>
{#if remoteState.autofetch}
	<span id={statusId} class="sr-only">{fetchStatus}</span>
{/if}
