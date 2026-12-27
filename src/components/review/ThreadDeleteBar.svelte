<script lang="ts">
import CancelConfirm from "../../lib/ui/CancelConfirm.svelte";

interface Props {
	onconfirm: () => void;
	oncancel: () => void;
}

const { onconfirm, oncancel }: Props = $props();
</script>

<div
	class="flex items-center gap-2 bg-danger-bg shadow-hairline-top py-1 pr-1 pl-3 text-callout text-text"
>
	<span>Delete this thread and its replies? This cannot be undone.</span>
	<span class="flex-1"></span>
	<CancelConfirm
		size="sm"
		cancel={{ onclick: oncancel }}
		confirm={{ label: "Delete", tone: "danger", onclick: onconfirm }}
	/>
</div>
