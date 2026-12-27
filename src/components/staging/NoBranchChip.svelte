<script lang="ts">
import GitBranchPlus from "@lucide/svelte/icons/git-branch-plus";
import Chip from "../../lib/ui/Chip.svelte";
import CreateBranchDialog from "../CreateBranchDialog.svelte";

interface Props {
	repoPath: string;
}

const { repoPath }: Props = $props();

let naming = $state(false);
</script>

<Chip
	tone="warning"
	truncate
	tooltip="Create a branch to keep the commits you make here"
	onclick={() => (naming = true)}
	><GitBranchPlus />
	<span>no branch</span></Chip
>

{#if naming}
	<CreateBranchDialog {repoPath} onclose={() => (naming = false)} />
{/if}
