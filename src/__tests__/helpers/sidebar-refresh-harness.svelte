<script lang="ts">
import BranchSidebar from "../../components/sidebar/BranchSidebar.svelte";
import Button from "../../lib/ui/Button.svelte";
import { sidebarOf } from "./sidebar-props.js";

const sidebar = sidebarOf("/repo");
let refreshSignal = $state(0);
</script>

<Button
	onclick={() => {
		refreshSignal += 1;
	}}
	>Complete command</Button
>
<BranchSidebar {...sidebar} {refreshSignal} refreshImmediately={true} />
