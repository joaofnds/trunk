<script lang="ts">
import {
	DROPPED_FOLDERS,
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
	><span aria-hidden="true">{DROPPED_FOLDERS}</span>
{/if}<PathMatchText
	text={path.kept}
	positions={path.positions}
	offset={path.dropped.length}
/>
