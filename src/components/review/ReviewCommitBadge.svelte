<script lang="ts">
import {
	linkCommitReferences,
	reviewCommitLinks,
} from "../../lib/review-commit-links.svelte.js";
import Badge from "../../lib/ui/Badge.svelte";

interface Props {
	hash: string;
}

let { hash }: Props = $props();
const shown = $derived(hash.slice(0, 7));
const commitLinks = reviewCommitLinks();
</script>

{#key shown}
	<Badge variant="label" title={hash}>
		<span {@attach linkCommitReferences(commitLinks, shown, hash)}
			>{shown}</span
		>
	</Badge>
{/key}
