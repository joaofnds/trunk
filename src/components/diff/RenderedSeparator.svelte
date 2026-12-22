<script lang="ts">
import { plural } from "../../lib/plural.js";

let { lines }: { lines: number } = $props();
</script>

<div class="rendered-sep">
	<span class="rendered-sep-label">{plural(lines, "line")} hidden</span>
</div>

<style>
.rendered-sep {
	display: flex;
	align-items: center;
	gap: var(--space-3);
	padding: var(--space-3) var(--space-4);
	background: var(--color-bg);
}
.rendered-sep::before,
.rendered-sep::after {
	content: "";
	flex: 1;
	height: 1px;
	background: var(--color-border);
}
.rendered-sep-label {
	color: var(--color-text-muted);
	font-size: var(--text-small);
	letter-spacing: var(--tracking-wide);
	white-space: nowrap;
}
</style>
