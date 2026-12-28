<script lang="ts">
interface Props {
	name: string;
}

const { name }: Props = $props();
</script>

<span class="side-name">{` ${name}`}</span>

<style>
@container (max-width: 20rem) {
	.side-name {
		display: none;
	}
}
</style>
