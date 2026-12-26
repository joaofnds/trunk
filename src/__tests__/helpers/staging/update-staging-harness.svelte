<script lang="ts">
import { untrack } from "svelte";
import { provideUpdatePreparation } from "../../../lib/updates/updates-context.js";
import type { UpdatePreparation } from "../../../lib/updates/updates-lifecycle.js";
import StagingOnTree from "./staging-on-tree.svelte";
import { stagingPanelProps } from "./staging-props.js";

const { preparation }: { preparation: UpdatePreparation } = $props();
provideUpdatePreparation(untrack(() => preparation));
</script>

<StagingOnTree {...stagingPanelProps()} />
