<script lang="ts">
import type { Thread } from "../../lib/command-replies.js";
import type { DiffThreads } from "../../lib/diff/diff-threads.js";
import {
	deleteThread,
	editThread,
} from "../../lib/review/review-comment-actions.js";
import ThreadCard from "../review/ThreadCard.svelte";

// A thread as every diff view draws it among the lines, and under the note of a
// file with no changes, so the views cannot draw it differently.
interface Props {
	thread: Thread;
	virtualized?: boolean;
	rangeAttached?: boolean;
	split?: boolean;
	repoPath: string;
	threads: DiffThreads;
}

let {
	thread,
	repoPath,
	threads,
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
	folds={threads.folds}
	{repoPath}
	onedit={(id, text) => editThread(repoPath, id, text)}
	ondelete={(id) => deleteThread(repoPath, id)}
	editorSessionForThread={threads.editorFor}
/>
