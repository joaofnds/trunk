<script lang="ts">
import { untrack } from "svelte";
import { PushRecovery } from "../../lib/remote/push-recovery.svelte.js";
import type { RemoteState } from "../../lib/remote/remote-state.svelte.js";
import type { RepositoryChanges } from "../../lib/repository-changes.js";
import { getScheduler } from "../../lib/scheduler.js";
import Button from "../../lib/ui/Button.svelte";

interface Props {
	repoPath: string;
	remoteState: RemoteState;
	changes: RepositoryChanges;
}

const { repoPath, remoteState, changes }: Props = $props();

const recovery = new PushRecovery(getScheduler(), {
	repository: () => repoPath,
	remote: () => remoteState,
	changes: untrack(() => changes),
});
const shown = $derived(recovery.shown);
</script>

<style>
.recovery-surface {
	flex-shrink: 0;
	/* No declared height: this one wraps to several lines by design. The rules
       are still paint, so they cost it no space of its own. */
	min-height: var(--banded-lg-h);
	padding: var(--space-1) var(--space-3);
	box-shadow: var(--shadow-hairline);
	background: var(--color-banner-warning-bg);
}
.recovery-body {
	display: flex;
	align-items: center;
	gap: var(--space-2);
}
.recovery-text {
	font-size: var(--text-callout);
	color: var(--color-text);
	flex: 1;
	min-width: 0;
}
</style>

{#if shown}
	<div class="recovery-surface" role="alert">
		<div class="recovery-body">
			{#if shown.kind === "message"}
				<span
					class="recovery-text max-h-dropdown-max overflow-y-auto whitespace-pre-line wrap-anywhere"
					>{shown.text}</span
				>
				<div class="flex shrink-0 gap-1">
					<Button size="sm" onclick={() => recovery.dismiss()}>Dismiss</Button>
				</div>
			{:else if shown.kind === "diverged"}
				<span class="recovery-text">
					Push to <strong>{shown.remote}</strong> rejected because
					<strong>{shown.branch}</strong>
					has diverged from the remote.
				</span>
				<div class="flex shrink-0 gap-1">
					<Button
						size="sm"
						variant="primary"
						onclick={() => recovery.pull()}
						disabled={remoteState.running !== null}
						>Pull</Button
					>
					<Button
						size="sm"
						variant="danger"
						onclick={() => recovery.forcePush(shown)}
						disabled={remoteState.running !== null}
						>Force Push</Button
					>
					<Button
						size="sm"
						onclick={() => recovery.dismiss()}
						disabled={remoteState.running !== null}
						>Cancel</Button
					>
				</div>
			{:else if shown.kind === "publish"}
				<span class="recovery-text">
					<strong>{shown.branch}</strong> does not track a branch on
					<strong>{shown.remote}</strong> yet.
				</span>
				<div class="flex shrink-0 gap-1">
					<Button
						size="sm"
						variant="primary"
						onclick={() => recovery.publish(shown)}
						disabled={remoteState.running !== null}
						>Push and Track</Button
					>
					<Button
						size="sm"
						onclick={() => recovery.dismiss()}
						disabled={remoteState.running !== null}
						>Cancel</Button
					>
				</div>
			{:else}
				<span class="recovery-text">
					Force push to <strong>{shown.remote}</strong> refused because
					<strong>{shown.branch}</strong>
					has remote commits you haven&rsquo;t integrated. Pull to include them,
					then push.
				</span>
				<div class="flex shrink-0 gap-1">
					<Button
						size="sm"
						variant="primary"
						onclick={() => recovery.pull()}
						disabled={remoteState.running !== null}
						>Pull</Button
					>
					<Button
						size="sm"
						onclick={() => recovery.dismiss()}
						disabled={remoteState.running !== null}
						>Cancel</Button
					>
				</div>
			{/if}
		</div>
	</div>
{/if}
