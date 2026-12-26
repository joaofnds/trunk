<script lang="ts">
import {
	linkCommitReferences,
	reviewCommitLinks,
} from "../../lib/review/review-commit-links.svelte.js";
import { shortOid } from "../../lib/short-oid.js";
import Badge from "../../lib/ui/Badge.svelte";

interface Props {
	hash: string;
}

const { hash }: Props = $props();
const shown = $derived(shortOid(hash));
const commitLinks = reviewCommitLinks();
</script>

{#key shown}
	<Badge variant="label" tooltip={hash}>
		<span
			{@attach linkCommitReferences(commitLinks, {
				source: shown,
				fullHash: hash,
			})}
			>{shown}</span
		>
	</Badge>
{/key}
