<script lang="ts">
import Download from "@lucide/svelte/icons/download";
import LoaderCircle from "@lucide/svelte/icons/loader-circle";
import RefreshCw from "@lucide/svelte/icons/refresh-cw";
import RotateCw from "@lucide/svelte/icons/rotate-cw";
import type { Snippet } from "svelte";
import type { UpdateStatus } from "../../lib/command-replies.js";
import Button from "../../lib/ui/Button.svelte";
import { dismissible } from "../../lib/ui/dismissible.js";
import { hangsFrom } from "../../lib/ui/hangs-from.js";
import Progress from "../../lib/ui/Progress.svelte";

interface Props {
	status: UpdateStatus | null;
	busy: boolean;
	frozen: boolean;
	waiting: boolean;
	open: boolean;
	children: Snippet<[() => void]>;
	onclose(): void;
	oncheck(): void;
	ondownload(version: string): void;
	onrestart(version: string): void;
}
let {
	status,
	busy,
	frozen,
	waiting,
	open = $bindable(),
	children,
	onclose,
	oncheck,
	ondownload,
	onrestart,
}: Props = $props();
let control: HTMLDivElement;
let trigger: HTMLDivElement;
let hovered = $state(false);
let focused = $state(false);
const visible = $derived(open || hovered || focused);
const checking = $derived(status?.phase === "checking");
const downloading = $derived(status?.phase === "downloading");
const ready = $derived(status?.phase === "ready");
const available = $derived(status?.phase === "available");
const percent = $derived(
	status?.total
		? Math.min(100, Math.round((status.downloaded / status.total) * 100))
		: null,
);
const label = $derived.by(() => {
	if (waiting) return "Waiting to restart…";

	if (checking) return "Checking for updates…";

	if (downloading) {
		return `Downloading update${percent === null ? "…" : `: ${percent}%`}`;
	}

	if (ready) return `Restart to update to ${status?.version}`;

	if (available) return `Download update ${status?.version}`;

	return "Check for updates";
});
function activate() {
	hovered = false;
	focused = false;
	if (busy && !downloading) open = true;
	else if (available && status?.version) ondownload(status.version);
	else if (ready && status?.version) onrestart(status.version);
	else if (status && ["idle", "manual"].includes(status.phase)) oncheck();
	else open = true;
}

function close() {
	if (frozen) return;

	if (inside(document.activeElement)) trigger.querySelector("button")?.focus();
	hovered = false;
	focused = false;
	open = false;
	onclose();
}

function inside(node: EventTarget | null): boolean {
	return node instanceof Node && control.contains(node);
}
</script>

<svelte:window
	onpointermove={({ target }) => {
		if (!inside(target)) hovered = false;
	}}
	onfocusin={({ target }) => (focused = inside(target))}
/>
<div bind:this={control} {@attach visible && dismissible(close)}>
	<div class="flex items-center" bind:this={trigger}>
		<Button
			icon
			aria-label={label}
			aria-expanded={visible}
			disabled={frozen}
			onclick={activate}
			onmouseenter={() => (hovered = true)}
			onmouseleave={({ relatedTarget }) => {
				if (!inside(relatedTarget)) hovered = false;
			}}
			onblur={({ relatedTarget }) => {
				if (!inside(relatedTarget)) focused = false;
			}}
		>
			<span
				class="flex items-center"
				class:text-accent={available || ready || downloading}
			>
				{#if downloading && percent !== null}
					<Progress shape="ring" value={percent} label="Update download" />
				{:else if downloading}
					<LoaderCircle size={14} class="animate-spin" />
				{:else if available}
					<Download size={14} />
				{:else if ready}
					<RotateCw size={14} />
				{:else if checking}
					<LoaderCircle size={14} class="animate-spin" />
				{:else}
					<RefreshCw size={14} />
				{/if}
			</span>
		</Button>
	</div>
	{#if visible}
		<div
			class="fixed z-popover flex w-dialog-min max-w-full flex-col"
			{@attach hangsFrom(() => trigger)}
		>
			{@render children(close)}
		</div>
	{/if}
</div>
