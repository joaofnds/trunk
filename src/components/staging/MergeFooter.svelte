<script lang="ts">
import type { StoppedOperation } from "../../lib/repo/stopped-operation.svelte.js";
import Button from "../../lib/ui/Button.svelte";
import Splitter from "../../lib/ui/Splitter.svelte";

interface Props {
	stopped: StoppedOperation;
	/** Whether no file is left in conflict, which the commit waits for. */
	resolved: boolean;
}

const { stopped, resolved }: Props = $props();
</script>

<Splitter variant="bar" fixed />
<div class="flex flex-wrap shrink-0 gap-2 p-2" data-testid="merge-footer">
	<div class="grid grow-3">
		<Button
			size="lg"
			variant="success"
			onclick={() => stopped.continueMerge()}
			busy={stopped.isRunning("continue")}
			disabled={!resolved || stopped.isHeld("continue")}
		>
			Commit merge
		</Button>
	</div>
	<div class="grid grow">
		<Button
			size="lg"
			variant="danger"
			onclick={() => stopped.abort("Merge")}
			busy={stopped.isRunning("abort")}
			disabled={stopped.isHeld("abort")}
		>
			Abort Merge
		</Button>
	</div>
</div>
