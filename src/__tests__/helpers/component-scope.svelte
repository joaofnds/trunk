<script lang="ts">
import { untrack } from "svelte";

interface Props {
	init: () => void;
}

let { init }: Props = $props();

untrack(() => init());
</script>
