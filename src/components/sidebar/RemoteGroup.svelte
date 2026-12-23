<script lang="ts">
import type { Snippet } from "svelte";
import {
	type GroupState,
	visibilityVerb,
} from "../../lib/refs/ref-visibility.js";
import RowAction from "../../lib/ui/RowAction.svelte";
import VisibilityIcon from "./VisibilityIcon.svelte";

interface Props {
	name: string;
	/** Whether a search leaves out some of its branches. */
	filtered: boolean;
	/**
	 * How much of this remote is hidden, derived from its rows so the icon can never
	 * contradict them.
	 */
	groupState: GroupState;
	ontogglevisibility: () => void;
	children: Snippet;
}

const { name, filtered, groupState, ontogglevisibility, children }: Props =
	$props();

const allHidden = $derived(groupState === "all");
</script>

<div>
	<div
		data-testid="remote-group-subheader"
		class="h-bar py-0 pr-2 pl-4 text-small text-text-subtle font-medium font-mono flex items-center"
	>
		<span class="flex-1 min-w-0 overflow-hidden text-ellipsis">{name}</span>
		<RowAction
			data-testid="remote-group-visibility-btn"
			onclick={ontogglevisibility}
			aria-label="{visibilityVerb(allHidden)} {filtered
				? "matching"
				: "all"} {name} branches"
			data-group-state={groupState}
		>
			<VisibilityIcon hidden={allHidden} />
		</RowAction>
	</div>
	{@render children()}
</div>
