<script lang="ts">
const { name }: { name: string } = $props();
</script>

<span class="group-name truncate">{name}</span>

<style>
.group-name {
	max-inline-size: calc(28 * var(--u));
}
</style>
