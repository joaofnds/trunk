<script lang="ts">
import { untrack } from "svelte";
import ThreadCard from "../../components/review/ThreadCard.svelte";
import type { Thread } from "../../lib/command-replies.js";
import { ThreadEditorSession } from "../../lib/review/review-editors.svelte.js";
import {
	provideReviewVisibility,
	type ReviewVisibility,
} from "../../lib/review/review-visibility.svelte.js";

interface Props {
	visibility: ReviewVisibility;
	thread: Thread;
	variant: "panel" | "inline";
}

let { visibility, thread, variant }: Props = $props();

// A context is set once, at mount, so the first visibility is the only one.
provideReviewVisibility(untrack(() => visibility));
</script>

<ThreadCard
	{thread}
	{variant}
	repoPath="/repo"
	onedit={async () => true}
	ondelete={() => {}}
	confirmDelete={true}
	editor={new ThreadEditorSession()}
/>
