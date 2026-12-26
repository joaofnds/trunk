<script lang="ts">
import { plural } from "../../lib/plural.js";

const { lines }: { lines: number } = $props();
</script>

<div class="rendered-sep flex items-center gap-3 py-3 px-4 bg-bg">
	<span
		class="text-small leading-normal tracking-wide whitespace-nowrap text-text-muted"
		>{plural(lines, "line")} hidden</span
	>
</div>

<style>
.rendered-sep::before,
.rendered-sep::after {
	content: "";
	flex: 1;
	height: 1px;
	background: var(--color-border);
}
</style>
