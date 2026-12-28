<script lang="ts">
import { diffLineText } from "../../../components/diff/DiffLineText.svelte";
import type { DiffLine } from "../../../lib/command-replies.js";

const { line }: { line: DiffLine } = $props();
</script>

{@render diffLineText(line, true, null, null)}
