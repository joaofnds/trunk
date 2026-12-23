<script lang="ts">
import type { Thread } from "../../lib/command-replies.js";
import {
	deleteThread,
	editThread,
} from "../../lib/review/review-comment-actions.js";
import type { ThreadEditorSession } from "../../lib/review/review-editors.svelte.js";
import type { ThreadFolds } from "../../lib/review/thread-folds.svelte.js";
import ThreadCard from "../review/ThreadCard.svelte";

// A thread as every diff view draws it among the lines, and under the note of a
// file with no changes, so the views cannot draw it differently.
interface Props {
	thread: Thread;
	virtualized?: boolean;
	rangeAttached?: boolean;
	split?: boolean;
	repoPath: string;
	/** Which threads are folded, shared with the views the diff switches to. */
	folds: ThreadFolds;
	editorSessionForThread?: (thread: Thread) => ThreadEditorSession;
}

let {
	thread,
	repoPath,
	folds,
	editorSessionForThread,
	virtualized = false,
	rangeAttached,
	split,
}: Props = $props();
</script>

<ThreadCard
	variant="inline"
	{virtualized}
	{rangeAttached}
	{split}
	confirmDelete={false}
	{thread}
	{folds}
	{repoPath}
	onedit={(id, text) => editThread(repoPath, id, text)}
	ondelete={(id) => deleteThread(repoPath, id)}
	{editorSessionForThread}
/>
