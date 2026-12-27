<script lang="ts">
import ChevronRight from "@lucide/svelte/icons/chevron-right";

interface Props {
	open: boolean;
}

const { open }: Props = $props();

const TURN = "transition-transform motion-reduce:transition-none";
</script>

<ChevronRight
	size={12}
	aria-hidden="true"
	class={[TURN, open && "rotate-90"]}
/>
