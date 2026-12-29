<script lang="ts">
import {
	DROPPED_FOLDERS_MARK,
	type ShownPath,
} from "../../lib/files/drop-folders.js";
import PathMatchText from "./PathMatchText.svelte";

interface Props {
	path: ShownPath;
}

const { path }: Props = $props();
</script>

{#if path.dropped}
	<span class="sr-only" data-testid="path-dropped">{path.dropped}</span
	><span aria-hidden="true">{DROPPED_FOLDERS_MARK}</span>
{/if}<PathMatchText
	text={path.kept}
	positions={path.matchedPositions}
	offset={path.dropped.length}
/>
