<script lang="ts">
interface Props {
	/** Left out where only the column's width counts. */
	number?: number;
}

const { number }: Props = $props();
</script>

<span class="line-no shrink-0 text-right pr-2 text-text-muted select-none"
	>{number}</span
>

<style>
.line-no {
	width: calc(12 * var(--u));
}
</style>
