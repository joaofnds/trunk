<script lang="ts">
import type { Thread } from "../../lib/command-replies.js";
import type { DiffThreads } from "../../lib/diff/diff-threads.js";
import {
	deleteThread,
	editThread,
} from "../../lib/review/review-comment-actions.js";
import ThreadCard, { type RangeAttachment } from "../review/ThreadCard.svelte";

interface Props {
	thread: Thread;
	virtualized?: boolean;
	attachment?: RangeAttachment;
	split?: boolean;
	repoPath: string;
	threads: DiffThreads;
}

let {
	thread,
	repoPath,
	threads,
	virtualized = false,
	attachment,
	split,
}: Props = $props();
</script>

<ThreadCard
	variant="inline"
	{virtualized}
	{attachment}
	{split}
	confirmDelete={false}
	{thread}
	folds={threads.folds}
	{repoPath}
	onedit={(id, text) => editThread(repoPath, id, text)}
	ondelete={(id) => deleteThread(repoPath, id)}
	editorSessionForThread={threads.editorFor}
/>
