<script lang="ts">
import File from "@lucide/svelte/icons/file";
import type { Snippet } from "svelte";
import type { Thread } from "../../lib/command-replies.js";
import { plural } from "../../lib/plural.js";
import type {
	ReviewFile,
	ReviewGroup,
} from "../../lib/review/review-sections.js";
import type { ShownThreads } from "../../lib/review/shown-threads.svelte.js";
import LinkButton from "../../lib/ui/LinkButton.svelte";
import FilePathLabel from "../files/FilePathLabel.svelte";
import FoldBar from "./FoldBar.svelte";
import ReviewMeta from "./ReviewMeta.svelte";

interface Props {
	group: ReviewGroup;
	file: ReviewFile;
	threads: ShownThreads;
	card: Snippet<[Thread]>;
	onopen: () => void;
}

const { group, file, threads, card, onopen }: Props = $props();

const folded = $derived(threads.isFileFolded(group, file));
const gone = $derived(group.kind === "gone");
</script>

<div
	data-review-file
	class="flex flex-col gap-2"
	style:display={threads.hides(file.threads) ? "none" : "flex"}
>
	<div class="review-file-head flex h-bar min-w-0 bg-bg text-text-subtle">
		<FoldBar
			noun="file"
			inset="file"
			collapsed={folded}
			ontoggle={() => threads.toggleFile(group, file)}
		>
			<File size={12} class="shrink-0" aria-hidden="true" />
			<span class="pointer-events-auto flex min-w-0 text-text">
				<LinkButton
					truncate
					aria-label="Open {file.path}"
					title={gone ? "Commit was garbage-collected" : `Open ${file.path}`}
					disabled={gone}
					onclick={onopen}
				>
					<FilePathLabel path={file.path} />
				</LinkButton>
			</span>
			<span class="flex-1"></span>
			<ReviewMeta>{plural(threads.count(file.threads), "thread")}</ReviewMeta>
		</FoldBar>
	</div>
	<ul
		class="flex flex-col gap-2 list-none m-0 p-0"
		style:display={folded ? "none" : "flex"}
	>
		{#each file.threads as thread (thread.id)}
			<li style:display={threads.shows(thread) ? "list-item" : "none"}>
				{@render card(thread)}
			</li>
		{/each}
	</ul>
</div>

<style>
/* A file's bar stays under its commit's head while the file's threads scroll,
   so every card in view shows its branch, its commit and its file. */
.review-file-head {
	position: sticky;
	top: calc(2 * var(--bar-h));
	z-index: 2;
}
</style>
