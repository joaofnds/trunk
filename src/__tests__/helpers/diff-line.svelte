<script lang="ts">
import { diffLineText } from "../../components/diff/DiffLineText.svelte";
import type { DiffLine } from "../../lib/types.js";

let { line }: { line: DiffLine } = $props();
</script>

{@render diffLineText(line, true, null)}
