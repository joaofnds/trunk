<script lang="ts">
import type { AppUpdates } from "../../lib/updates/app-updates.svelte.js";
import UpdateControl from "./UpdateControl.svelte";
import UpdatePanel from "./UpdatePanel.svelte";

interface Props {
	updates: AppUpdates;
}

let { updates }: Props = $props();

const RETRY_LABEL = {
	status: "Retry update status",
	readiness: "Retry startup verification",
};
const retry = $derived(
	updates.failedStep
		? {
				label: RETRY_LABEL[updates.failedStep],
				run: () => updates.retryFailedStep(),
			}
		: undefined,
);
</script>

{#if updates.shown}
	<div class="flex shrink-0 items-center border-l border-border pl-2 pr-3">
		<UpdateControl
			status={updates.status}
			busy={updates.busy}
			frozen={updates.frozen}
			waiting={updates.waiting}
			bind:open={updates.open}
			onclose={() => updates.dismissRestart()}
			oncheck={() => updates.check()}
			ondownload={(version) => updates.download(version)}
			onrestart={(version) => updates.askToRestart(version)}
		>
			{#snippet children(closePanel)}
				<UpdatePanel
					status={updates.status}
					busy={updates.busy}
					frozen={updates.frozen}
					waiting={updates.waiting}
					error={updates.error}
					confirmVersion={updates.confirming}
					{retry}
					onclose={closePanel}
					onenable={() => updates.enable()}
					oncheck={() => updates.check()}
					ondownload={(version) => updates.download(version)}
					onrestart={(version) => updates.askToRestart(version)}
					onconfirmcancel={() => updates.dismissRestart()}
					onwaitcancel={() => updates.preparation.cancel()}
					onconfirm={(version) => updates.confirmRestart(version)}
					oncancel={() => updates.cancelDownload()}
				/>
			{/snippet}
		</UpdateControl>
	</div>
{/if}
