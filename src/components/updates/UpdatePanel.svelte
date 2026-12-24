<script lang="ts">
import type { UpdateStatus } from "../../lib/command-replies.js";
import Button from "../../lib/ui/Button.svelte";
import Popover from "../../lib/ui/Popover.svelte";
import Progress from "../../lib/ui/Progress.svelte";
import StatusDot from "../../lib/ui/StatusDot.svelte";
import { releaseUrl } from "../../lib/updates/updates.js";

interface Props {
	status: UpdateStatus | null;
	busy: boolean;
	frozen: boolean;
	waiting: boolean;
	error: string | null;
	confirmVersion: string | null;
	retry: { label: string; run(): void } | undefined;
	onclose(): void;
	onenable(): void;
	oncheck(): void;
	ondownload(version: string): void;
	onrestart(version: string): void;
	onconfirm(version: string): void;
	onconfirmcancel(): void;
	onwaitcancel(): void;
	oncancel(): void;
}

let {
	status,
	busy,
	frozen,
	waiting,
	error,
	confirmVersion,
	retry,
	onclose,
	onenable,
	oncheck,
	ondownload,
	onrestart,
	onconfirm,
	onconfirmcancel,
	onwaitcancel,
	oncancel,
}: Props = $props();
const downloading = $derived(status?.phase === "downloading");
const manual = $derived(!status?.eligible || !status.adopted);
const recovery = $derived(status?.phase === "recovery");
const percent = $derived(
	status?.total
		? Math.min(100, Math.round((status.downloaded / status.total) * 100))
		: null,
);
/** An action whose work runs through `busy`. */
type Action = "retry" | "confirm" | "download" | "check" | "enable";
/** The action pressed last, whose work `busy` holds until it ends. Work the
 *  panel did not start, such as a check the app runs itself, has none. */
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

/** Whether `action` waits on work another action started. */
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
	class="text-body"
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
		{#if status?.message && status.message !== error}
			<p role="status" class="break-words">{status.message}</p>
		{/if}
		{#if recovery}
			<p class="text-text-muted"
				>Use your original installation method to update Trunk. Keep your
				application data when reinstalling.</p
			>
		{:else if waiting}
			<p role="status">Trunk will restart when the current work finishes.</p>
			<div class="flex justify-end">
				<Button size="sm" onclick={onwaitcancel}>Cancel restart</Button>
			</div>
		{:else if frozen}
			<p role="status"
				>{status?.phase === "installing"
					? "Installing and restarting…"
					: "Saving drafts and preparing to restart…"}</p
			>
		{:else if confirmVersion}
			<h4 class="font-medium">Restart and install {confirmVersion}?</h4>
			<p class="text-text-muted"
				>Trunk will save your supported drafts and restart once the work in
				progress finishes.</p
			>
			<div class="flex flex-wrap justify-end gap-2">
				<Button size="sm" onclick={onconfirmcancel}>Cancel</Button>
				<Button
					size="sm"
					variant="primary"
					busy={running === "confirm"}
					disabled={held("confirm")}
					onclick={() => press("confirm", confirm)}
					>Restart and install {confirmVersion}</Button
				>
			</div>
		{:else if !status}
			<p class="text-text-muted">Update status unavailable</p>
		{:else if status.phase === "checking"}
			<p role="status">Checking for updates…</p>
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
				<p class="text-text-muted"
					>Installed version {status.current_version}</p
				>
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
			{#if status.eligible}
				<p class="text-text-muted"
					>Enable in-app installation only for a copy installed directly,
					outside Homebrew, your organization, or another package manager.</p
				>
				<Button
					size="sm"
					busy={running === "enable"}
					disabled={held("enable")}
					onclick={() => press("enable", onenable)}
					>Enable updates for this copy</Button
				>
			{/if}
		{:else if downloading}
			<p role="status" class="flex items-center gap-2">
				{#if percent === null}
					<StatusDot tone="busy" />
				{/if}
				Downloading{percent === null ? "…" : `: ${percent}%`}
			</p>
			{#if percent !== null}
				<Progress value={percent} label="Update download" />
			{/if}
			<Button size="sm" onclick={oncancel}>Cancel download</Button>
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
		{#if !frozen || recovery}
			<div class="flex items-center justify-between gap-3">
				<a
					class="text-accent underline"
					href={releaseUrl(recovery ? null : (status?.version ?? null))}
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
