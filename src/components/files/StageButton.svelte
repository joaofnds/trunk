<script lang="ts" module>
import type { IndexAction } from "../../lib/staging/working-tree-file.js";

export interface RowStaging {
	readonly action: IndexAction;
	readonly run: () => void;
}
</script>

<script lang="ts">
import Minus from "@lucide/svelte/icons/minus";
import Plus from "@lucide/svelte/icons/plus";
import { singleClick } from "../../lib/single-click.js";
import RowAction from "../../lib/ui/RowAction.svelte";

interface Props {
	staging: RowStaging;
	what: "file" | "directory";
	busy: boolean;
	oncontextmenu: (event: MouseEvent) => void;
}

const { staging, what, busy, oncontextmenu }: Props = $props();

const LOOKS = {
	stage: { verb: "Stage", tone: "success", Icon: Plus },
	unstage: { verb: "Unstage", tone: "warning", Icon: Minus },
} as const;

const look = $derived(LOOKS[staging.action]);
</script>

<RowAction
	tone={look.tone}
	{busy}
	onclick={(event: MouseEvent) => singleClick(event, staging.run)}
	{oncontextmenu}
	aria-label="{look.verb} {what}"
>
	<look.Icon />
</RowAction>
