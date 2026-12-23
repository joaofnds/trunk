<script lang="ts">
import Redo2 from "@lucide/svelte/icons/redo-2";
import Undo2 from "@lucide/svelte/icons/undo-2";
import { RepoUndo } from "../../lib/repo/repo-undo.svelte.js";
import { onUndoKeys } from "../../lib/repo/undo-keys.js";
import { getScheduler } from "../../lib/scheduler.js";
import Button from "../../lib/ui/Button.svelte";

interface Props {
	repoPath: string;
	/** The commit the graph shows as HEAD, or null before it has shown one. */
	shownHeadOid: string | null;
}

let { repoPath, shownHeadOid }: Props = $props();

const steps = new RepoUndo(
	{ repoPath: () => repoPath, shownHeadOid: () => shownHeadOid },
	getScheduler(),
);
onUndoKeys(steps);
</script>

<Button
	icon
	disabled={!steps.canUndo}
	onclick={() => steps.undo()}
	aria-label="Undo"
	tooltip={steps.undoLabel}
>
	<Undo2 size={14} />
</Button>
<Button
	icon
	disabled={!steps.canRedo}
	onclick={() => steps.redo()}
	aria-label="Redo"
	tooltip={steps.redoLabel}
>
	<Redo2 size={14} />
</Button>
