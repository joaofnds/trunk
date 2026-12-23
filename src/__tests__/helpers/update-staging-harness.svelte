<script lang="ts">
import { untrack } from "svelte";
import StagingPanel from "../../components/staging/StagingPanel.svelte";
import { provideUpdatePreparation } from "../../lib/updates/updates-context.js";
import type { UpdatePreparation } from "../../lib/updates/updates-lifecycle.js";
import { stagingPanelProps } from "./staging-props.js";

let { preparation }: { preparation: UpdatePreparation } = $props();
provideUpdatePreparation(untrack(() => preparation));
</script>

<StagingPanel {...stagingPanelProps()} />
