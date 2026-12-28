<script lang="ts">
import type { Snippet } from "svelte";

interface Props {
	/** The field it is about carries this as its `aria-describedby`. */
	readonly id: string;
	readonly children: Snippet;
}

const { id, children }: Props = $props();
</script>

<!-- Its width takes no part in sizing what holds it, so a dialog as wide as its
     content keeps its width when the sentence arrives. -->
<p
	{id}
	role="alert"
	class="w-0 min-w-full pt-1 text-small text-danger wrap-anywhere"
	>{@render children()}</p
>
