<script lang="ts">
import GitCommitVertical from "@lucide/svelte/icons/git-commit-vertical";
import type { ThreadFollow } from "../../lib/command-replies.js";
import Age from "../Age.svelte";
import ReviewCommitBadge from "./ReviewCommitBadge.svelte";

interface Props {
	follow: ThreadFollow;
}

const { follow }: Props = $props();
</script>

<div
	class="flex h-control items-center gap-2 overflow-hidden whitespace-nowrap px-3 text-small text-text-muted"
>
	<span class="inline-flex w-control-sm shrink-0 justify-center">
		<GitCommitVertical size={12} aria-hidden="true" />
	</span>
	<span>Followed its commit from</span>
	<ReviewCommitBadge hash={follow.from} />
	<span>to</span>
	<ReviewCommitBadge hash={follow.to} />
	<span aria-hidden="true">·</span>
	<Age at={follow.created_at} omitsAgo />
</div>
