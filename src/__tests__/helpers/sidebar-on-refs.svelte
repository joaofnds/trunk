<script lang="ts">
import { type ComponentProps, untrack } from "svelte";
import BranchSidebar from "../../components/sidebar/BranchSidebar.svelte";
import type { GraphResponse } from "../../lib/command-replies.js";
import { HiddenRefs } from "../../lib/refs/hidden-refs.svelte.js";
import { RepoRefs } from "../../lib/refs/repo-refs.svelte.js";
import type { RepositoryChanges } from "../../lib/repository-changes.js";
import { getScheduler } from "../../lib/scheduler.js";

interface Props
	extends Omit<ComponentProps<typeof BranchSidebar>, "refs" | "hidden"> {
	changes: RepositoryChanges;
	/** How many rows the graph holds. */
	loadedRows: number;
	onlaidout: (graph: GraphResponse) => void;
	onhiddenknown: () => void;
}

const { changes, loadedRows, onlaidout, onhiddenknown, ...sidebar }: Props =
	$props();

/** What the sidebar lists, as the repository's view hands it over. */
const path = untrack(() => sidebar.repoPath);
const refs = new RepoRefs(
	path,
	getScheduler(),
	untrack(() => changes),
);
const hidden = new HiddenRefs(path, {
	get listening() {
		return changes.listening;
	},
	loadedRows: () => loadedRows,
	onlaidout: (graph) => onlaidout(graph),
});

$effect(() => {
	if (hidden.known) untrack(onhiddenknown);
});
</script>

<BranchSidebar {...sidebar} {refs} {hidden} />
