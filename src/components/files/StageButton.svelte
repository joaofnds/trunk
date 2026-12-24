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
	oncontextmenu: (e: MouseEvent) => void;
}

const { staging, what, oncontextmenu }: Props = $props();

const LOOKS = {
	stage: { verb: "Stage", tone: "success", Icon: Plus },
	unstage: { verb: "Unstage", tone: "warning", Icon: Minus },
} as const;

const look = $derived(LOOKS[staging.action]);
</script>

<RowAction
	size="compact"
	tone={look.tone}
	onclick={(e: MouseEvent) => singleClick(e, staging.run)}
	{oncontextmenu}
	aria-label="{look.verb} {what}"
>
	<look.Icon size={12} />
</RowAction>
