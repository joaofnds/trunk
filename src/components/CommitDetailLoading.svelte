<script lang="ts">
import type { CommitNav } from "../lib/types.js";
import CommitDetailToolbar from "./CommitDetailToolbar.svelte";

interface Props {
	oid: string;
	onclose: () => void;
	nav?: CommitNav | null;
	onnavigate?: (oid: string) => void;
	pagerKeys?: boolean;
	/** The machine the commit's read waits for, while it cannot be reached. */
	awaiting?: string | null;
}

let {
	oid,
	onclose,
	nav = null,
	onnavigate,
	pagerKeys = true,
	awaiting = null,
}: Props = $props();

const shortOid = $derived(oid.slice(0, 7));
</script>

<div
	class="w-full min-w-0 flex flex-col h-full overflow-hidden bg-surface"
	data-testid="commit-detail-pending"
>
	<CommitDetailToolbar
		{oid}
		{shortOid}
		{onclose}
		{nav}
		{onnavigate}
		{pagerKeys}
	/>
	<div
		role="status"
		class="flex-1 min-h-0 flex items-center justify-center text-text-subtle text-body"
	>
		{#if awaiting === null}
			Loading commit {shortOid}…
		{:else}
			Commit {shortOid} opens once {awaiting} answers.
		{/if}
	</div>
</div>
