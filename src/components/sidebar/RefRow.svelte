<script lang="ts">
import type { HiddenRefs } from "../../lib/refs/hidden-refs.svelte.js";
import { checksOut, type ListedRef } from "../../lib/refs/shown-ref.js";
import type { SidebarRefActions } from "../../lib/refs/sidebar-ref-actions.svelte.js";
import BranchRow from "./BranchRow.svelte";

interface Props {
	ref: ListedRef;
	/** What the row calls it, where its section already says part of the name. */
	name?: string;
	refused?: boolean;
	ahead?: number;
	behind?: number;
	hidden: HiddenRefs;
	actions: SidebarRefActions;
}

const {
	ref,
	name = ref.shown,
	refused,
	ahead,
	behind,
	hidden,
	actions,
}: Props = $props();

const isTag = $derived(ref.refType === "Tag");
</script>

<BranchRow
	{name}
	kind={isTag ? "tag" : "branch"}
	isHead={ref.isHead}
	isLoading={actions.isCheckingOut(ref)}
	{refused}
	{ahead}
	{behind}
	onclick={() => actions.goTo(ref.refName)}
	ondblclick={checksOut(ref) ? () => actions.checkOut(ref) : undefined}
	oncontextmenu={() => actions.openMenu(ref)}
	hidden={hidden.isHidden(ref)}
	ontogglevisibility={ref.isHead ? undefined : () => hidden.toggle([ref])}
/>
