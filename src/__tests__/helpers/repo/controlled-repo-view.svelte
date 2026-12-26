<script lang="ts">
import { type ComponentProps, untrack } from "svelte";
import RepoView from "../../../components/repo/RepoView.svelte";
import type { ContentMode } from "../../../lib/files/diff-modes.js";
import { repoViewProps } from "../repo-view-props.js";

const {
	contentMode: suppliedContentMode = "hunk",
	oncontentmodechange,
	...props
}: Partial<ComponentProps<typeof RepoView>> = $props();
const defaults = untrack(() => repoViewProps(props));
let contentMode = $derived<ContentMode>(suppliedContentMode);

function handleContentModeChange(mode: ContentMode) {
	contentMode = mode;
	oncontentmodechange?.(mode);
}
</script>

<RepoView
	{...defaults}
	{...props}
	{contentMode}
	oncontentmodechange={handleContentModeChange}
/>
