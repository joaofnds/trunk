<script lang="ts">
import { type ComponentProps, untrack } from "svelte";
import { provideUpdatePreparation } from "../../../lib/updates/updates-context.js";
import type { UpdatePreparation } from "../../../lib/updates/updates-lifecycle.js";
import RepoView from "./controlled-repo-view.svelte";

const {
	preparation,
	...props
}: ComponentProps<typeof RepoView> & { preparation: UpdatePreparation } =
	$props();
provideUpdatePreparation(untrack(() => preparation));
</script>

<RepoView {...props} />
