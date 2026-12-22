<script lang="ts">
import type { MatchRange } from "../../lib/literal-pattern.js";

const { text, match }: { text: string; match: MatchRange } = $props();
</script>

{text.slice(0, match.start)}<mark
	class="find-match inline-block max-w-full align-middle whitespace-pre-wrap wrap-anywhere"
	>{text.slice(match.start, match.end)}</mark
>{text.slice(match.end)}
