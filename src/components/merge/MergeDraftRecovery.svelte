<script lang="ts">
import type { FileKey } from "../../lib/files/file-status.js";
import Button from "../../lib/ui/Button.svelte";

interface Props {
	/** The files with a merge draft that the staging list no longer names. */
	paths: readonly FileKey[];
	onrecover: (path: FileKey) => void;
}

const { paths, onrecover }: Props = $props();
</script>

{#if paths.length}
	<section
		aria-label="Recover merge drafts"
		class="flex max-h-dropdown-max shrink-0 flex-col items-start gap-1 overflow-auto p-2"
	>
		{#each paths as path (path)}
			<Button size="sm" onclick={() => onrecover(path)}
				>Recover draft for {path}</Button
			>
		{/each}
	</section>
{/if}
