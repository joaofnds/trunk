<script lang="ts">
interface Props {
	rows: number;
	/** Insets the rows for a pane that holds nothing else. */
	inset?: boolean;
}

const { rows, inset = false }: Props = $props();
</script>

{#each { length: rows } as _}
	<div class="flex items-center gap-2 h-row animate-pulse" class:px-3={inset}>
		<div class="skeleton-ref rounded-full flex-shrink-0 bg-border h-3"></div>
		<div class="skeleton-graph rounded flex-shrink-0 bg-border h-full"></div>
		<div class="rounded flex-1 bg-border h-3"></div>
	</div>
{/each}

<style>
.skeleton-ref {
	width: calc(16 * var(--u));
}
.skeleton-graph {
	width: calc(8 * var(--u));
}
</style>
