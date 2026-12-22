<script lang="ts">
// Runs what may only be constructed while a component initialises, such as a
// class that ties listeners and effects to one.
import { untrack } from "svelte";

interface Props {
	init: () => void;
}

let { init }: Props = $props();

untrack(() => init());
</script>
