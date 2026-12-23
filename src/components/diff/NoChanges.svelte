<script lang="ts">
import type { FileDiff, Thread } from "../../lib/command-replies.js";
import type { ThreadEditorSession } from "../../lib/review/review-editors.svelte.js";
import type { ThreadFolds } from "../../lib/review/thread-folds.svelte.js";
import Button from "../../lib/ui/Button.svelte";
import ReviewEmpty from "../review/ReviewEmpty.svelte";
import InlineThread from "./InlineThread.svelte";

interface Props {
	/** The file, or undefined where the commit does not hold it. */
	file: FileDiff | undefined;
	ignoreWhitespace: boolean;
	onshowwhitespace: () => void;
	/** The file's threads, which no line of a diff is there to hang on. */
	threads: readonly Thread[];
	repoPath: string;
	folds: ThreadFolds;
	editorSessionForThread?: (thread: Thread) => ThreadEditorSession;
}

let {
	file,
	ignoreWhitespace,
	onshowwhitespace,
	threads,
	repoPath,
	folds,
	editorSessionForThread,
}: Props = $props();
</script>

{#snippet showWhitespace()}
	<Button size="base" onclick={onshowwhitespace}
		>Show whitespace changes</Button
	>
{/snippet}

<div class="h-full grid content-center-safe overflow-y-auto" data-thread-scroll>
	<!-- Without this, a rename with nothing in its content to show reads as a
	     diff that failed to load. A path has no spaces to wrap at, so the line
	     may break anywhere rather than run out of the box. -->
	{#if file?.status === "Renamed" && file.old_path}
		<ReviewEmpty
			title="Renamed without changes"
			actions={ignoreWhitespace ? showWhitespace : undefined}
		>
			<p class="wrap-anywhere">
				This file's content matches
				{file.old_path}{ignoreWhitespace ? " once whitespace is ignored" : ""}.
			</p>
		</ReviewEmpty>
	{:else if file && ignoreWhitespace}
		<ReviewEmpty title="No changes to show" actions={showWhitespace}>
			<p>Nothing is left to show with whitespace ignored.</p>
		</ReviewEmpty>
	{:else}
		<ReviewEmpty title="No changes to show">
			<p>This file has no diff here.</p>
		</ReviewEmpty>
	{/if}
	{#if threads.length > 0}
		<div class="flex flex-col gap-2 p-2">
			{#each threads as thread (thread.id)}
				<InlineThread {thread} {repoPath} {folds} {editorSessionForThread} />
			{/each}
		</div>
	{/if}
</div>
