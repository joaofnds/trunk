<script lang="ts">
import { type ComponentProps, untrack } from "svelte";
import StagingPanel from "../../../components/staging/StagingPanel.svelte";
import type { RepositoryChanges } from "../../../lib/repository-changes.js";
import { getScheduler } from "../../../lib/scheduler.js";
import { WorkingTree } from "../../../lib/staging/working-tree.svelte.js";

interface Props
	extends Omit<ComponentProps<typeof StagingPanel>, "workingTree"> {
	changes: RepositoryChanges;
}

const { changes, ...panel }: Props = $props();

const workingTree = new WorkingTree(
	untrack(() => panel.repoPath),
	{
		scheduler: getScheduler(),
		changes: untrack(() => changes),
		ignoresWhitespace: () => false,
		onstatus: () => {},
	},
);
</script>

<StagingPanel {...panel} {workingTree} />
