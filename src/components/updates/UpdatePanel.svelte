<script lang="ts">
import type { UpdateStatus } from "../../lib/command-replies.js";
import Button from "../../lib/ui/Button.svelte";
import CancelConfirm from "../../lib/ui/CancelConfirm.svelte";
import Popover from "../../lib/ui/Popover.svelte";
import Progress from "../../lib/ui/Progress.svelte";
import StatusLine from "../../lib/ui/StatusLine.svelte";
import { RELEASES, releaseUrl } from "../../lib/updates/updates.js";

interface Props {
	status: UpdateStatus | null;
	busy: boolean;
	frozen: boolean;
	waiting: boolean;
	error: string | null;
	confirmVersion: string | null;
	retry: { label: string; run(): void } | undefined;
	onclose(): void;
	oncheck(): void;
	ondownload(version: string): void;
	onrestart(version: string): void;
	onconfirm(version: string): void;
	onconfirmcancel(): void;
	onwaitcancel(): void;
	oncancel(): void;
}

const {
	status,
	busy,
	frozen,
	waiting,
	error,
	confirmVersion,
	retry,
	onclose,
	oncheck,
	ondownload,
	onrestart,
	onconfirm,
	onconfirmcancel,
	onwaitcancel,
	oncancel,
}: Props = $props();
const downloading = $derived(status?.phase === "downloading");
const manual = $derived(!status?.eligible);
const recovery = $derived(status?.phase === "recovery");
const percent = $derived(
	status?.total
		? Math.min(100, Math.round((status.downloaded / status.total) * 100))
		: null,
);
const message = $derived(
	status?.message && status.message !== error ? status.message : null,
);
const step = $derived.by(() => {
	if (recovery) return null;

	if (waiting) return "Trunk will restart when the current work finishes.";

	if (frozen) {
		return status?.phase === "installing"
			? "Installing and restarting…"
			: "Saving drafts and preparing to restart…";
	}

	if (confirmVersion) return null;

	if (status?.phase === "checking") return "Checking for updates…";

	return downloading ? "Downloading…" : null;
});
type Action = "retry" | "confirm" | "download" | "check";
let pressed = $state<Action | null>(null);
$effect(() => {
	if (!busy) pressed = null;
});
const running = $derived(busy ? pressed : null);

function retryNow() {
	retry?.run();
}

function confirm() {
	if (confirmVersion) onconfirm(confirmVersion);
}

function download() {
	if (status?.version) ondownload(status.version);
}

function press(action: Action, run: () => void) {
	pressed = action;
	run();
	if (!busy) pressed = null;
}

function held(action: Action): boolean {
	return busy && running !== action;
}

let panel: HTMLElement;
$effect(() => {
	if (frozen) panel.focus({ preventScroll: true });
});
</script>

<section
	bind:this={panel}
	aria-label="Trunk updates"
	tabindex="-1"
	data-update-panel
	class="flex min-h-0 flex-col text-body"
>
	<Popover variant="panel">
		<h3 class="text-callout font-semibold"
			>{status?.version ? `Trunk ${status.version}` : "Trunk updates"}</h3
		>
		{#if error}
			<p role="alert" class="text-danger break-words">{error}</p>
		{/if}
		{#if retry}
			<Button
				busy={running === "retry"}
				disabled={frozen || held("retry")}
				onclick={() => press("retry", retryNow)}
				>{retry.label}</Button
			>
		{/if}
		<StatusLine
			tone={step ? "busy" : undefined}
			children={(step ?? message) ? news : undefined}
		/>
		{#if recovery}
			<p class="text-text-muted"
				>The version you had before may still open it. Keep your application
				data if you reinstall.</p
			>
		{:else if waiting}
			<div class="flex justify-end">
				<Button size="sm" onclick={onwaitcancel}>Cancel restart</Button>
			</div>
		{:else if downloading}
			{#if percent !== null}
				<div class="flex items-center gap-2">
					<Progress value={percent} label="Update download" />
					<span class="shrink-0 text-callout tabular-nums text-text-muted"
						>{percent}%</span
					>
				</div>
			{/if}
			<Button size="sm" onclick={oncancel}>Cancel download</Button>
		{:else if step === null}
			{@render choices()}
		{/if}
		{#if !frozen || recovery}
			<div class="flex items-center justify-between gap-3">
				<a
					tabindex="0"
					class="text-accent underline"
					href={recovery ? RELEASES : releaseUrl(status?.version ?? null)}
					>{(manual && !status?.version) || recovery
						? "Download a release"
						: "Update details"}</a
				>
				{#if !frozen}
					<Button size="sm" variant="ghost" onclick={onclose}>Close</Button>
				{/if}
			</div>
		{/if}
	</Popover>
</section>

{#snippet news()}
	{step ?? message}
{/snippet}

{#snippet choices()}
	{#if confirmVersion}
		<h4 class="font-medium">Restart and install {confirmVersion}?</h4>
		<p class="text-text-muted"
			>Trunk will save your supported drafts and restart once the work in
			progress finishes.</p
		>
		<CancelConfirm
			size="sm"
			cancel={{ onclick: onconfirmcancel }}
			confirm={{
				label: `Restart and install ${confirmVersion}`,
				busy: running === "confirm",
				disabled: held("confirm"),
				onclick: () => press("confirm", confirm),
			}}
		/>
	{:else if !status}
		<p class="text-text-muted">Update status unavailable</p>
	{:else if manual}
		{#if status.phase === "available" && status.version}
			<p class="text-text-muted">Version {status.version} is available.</p>
			<Button
				size="sm"
				busy={running === "download"}
				disabled={held("download")}
				onclick={() => press("download", download)}
				>Download update</Button
			>
		{:else}
			<p class="text-text-muted">Installed version {status.current_version}</p>
		{/if}
		<p class="text-text-muted"
			>Install the release from GitHub, or use Homebrew or the package manager
			that installed this copy.</p
		>
		<Button
			size="sm"
			busy={running === "check"}
			disabled={held("check")}
			onclick={() => press("check", oncheck)}
			>Check for updates</Button
		>
	{:else if status.phase === "ready" && status.version}
		<p class="text-text-muted">Update ready. Restart Trunk to install it.</p>
		<Button
			size="sm"
			disabled={busy}
			onclick={() => status?.version && onrestart(status.version)}
			>Restart Trunk</Button
		>
	{:else if status.phase === "available" && status.version}
		<p class="text-text-muted">An update is available.</p>
		<Button
			size="sm"
			busy={running === "download"}
			disabled={held("download")}
			onclick={() => press("download", download)}
			>Download {status.version}</Button
		>
	{:else}
		<p class="text-text-muted">Installed version {status.current_version}</p>
		<Button
			size="sm"
			busy={running === "check"}
			disabled={held("check")}
			onclick={() => press("check", oncheck)}
			>Check for updates</Button
		>
	{/if}
{/snippet}
