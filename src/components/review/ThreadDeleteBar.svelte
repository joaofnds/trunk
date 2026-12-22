<script lang="ts">
import Button from "../../lib/ui/Button.svelte";

interface Props {
	onconfirm: () => void;
	oncancel: () => void;
}

let { onconfirm, oncancel }: Props = $props();
</script>

<div
	class="thread-delete-bar flex items-center gap-2 py-1 pr-1 pl-3 text-callout text-text"
>
	<span>Delete this thread and its replies? This cannot be undone.</span>
	<span class="flex-1"></span>
	<Button size="sm" variant="ghost" onclick={oncancel}>Cancel</Button>
	<Button size="sm" variant="danger" onclick={onconfirm}>Delete</Button>
</div>

<style>
.thread-delete-bar {
	background: var(--color-danger-bg);
	box-shadow: inset 0 1px 0 var(--color-border);
}
</style>
