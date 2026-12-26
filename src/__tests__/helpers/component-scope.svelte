<script lang="ts">
import { untrack } from "svelte";

interface Props {
	init: () => void;
}

const { init }: Props = $props();

untrack(() => init());
</script>
