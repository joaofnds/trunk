<script lang="ts">
import ChevronLeft from "@lucide/svelte/icons/chevron-left";
import X from "@lucide/svelte/icons/x";
import type { FileHistoryVisit } from "../lib/file-history-visit.svelte.js";
import { splitFilePath } from "../lib/file-path.js";
import { displayPath } from "../lib/file-status.js";
import Button from "../lib/ui/Button.svelte";

interface Props {
	visit: FileHistoryVisit;
}

let { visit }: Props = $props();
</script>

{#if visit.left}
	{@const path = displayPath(visit.left.path)}
	<div class="min-h-bar shadow-hairline px-1 flex items-center gap-1 shrink-0">
		<Button
			size="sm"
			variant="ghost"
			onclick={() => void visit.returnToHistory()}
		>
			<ChevronLeft size={12} aria-hidden="true" />
			Back to history
		</Button>
		<span
			class="min-w-0 flex-1 truncate text-small text-text-muted"
			title={path}
			>{splitFilePath(path).name}</span
		>
		<Button
			icon
			size="sm"
			variant="ghost"
			aria-label="Dismiss"
			tooltip="Dismiss"
			onclick={() => visit.dropReturn()}
			><X size={14} /></Button
		>
	</div>
{/if}
