<script lang="ts">
import type { TrackedFile } from "../../lib/command-replies.js";
import {
	createFileFinder,
	type FinderPurpose,
} from "../../lib/repo/file-finder.js";
import type { TallyMap } from "../../lib/review/comment-tallies.js";
import { tallyInWords, tallyTotal } from "../../lib/review/review-filter.js";
import CommentBadge from "../CommentBadge.svelte";
import FindPalette from "../FindPalette.svelte";
import FilePathLabel from "./FilePathLabel.svelte";

interface Props {
	files: readonly TrackedFile[] | null;
	purpose: FinderPurpose;
	commentTallies: TallyMap;
	onselect: (path: string) => void;
	onclose: () => void;
}

const { files, purpose, commentTallies, onselect, onclose }: Props = $props();

const WORDS: Record<
	FinderPurpose,
	{ title: string; label: string; placeholder: string }
> = {
	comment: {
		title: "Comment on a File",
		label: "Find a tracked file to comment on",
		placeholder: "Comment on a file…",
	},
	history: {
		title: "File History",
		label: "Find a tracked file to see its history",
		placeholder: "Find a file's history…",
	},
};

const words = $derived(WORDS[purpose]);
const findFiles = $derived(createFileFinder(files ?? []));

function rowLabel(file: TrackedFile): string {
	const parts = [file.path];
	if (file.changed) parts.push("changed");

	const tally = commentTallies.get(file.path);
	if (tally && tallyTotal(tally) > 0) {
		parts.push(tallyInWords(tally, "comment"));
	}

	return parts.join(", ");
}
</script>

<FindPalette
	title={words.title}
	label={words.label}
	placeholder={words.placeholder}
	listLabel="Tracked files"
	find={findFiles}
	keyOf={(file) => file.path}
	empty={files === null ? "Loading tracked files…" : "No tracked file matches"}
	{rowLabel}
	onchoose={(file) => onselect(file.path)}
	oncancel={onclose}
>
	{#snippet row(file)}
		{#if file.changed}
			<span
				aria-hidden="true"
				class="dot-slot dot rounded-full shrink-0 bg-accent"
			></span>
		{:else}
			<span aria-hidden="true" class="dot-slot shrink-0"></span>
		{/if}
		<FilePathLabel path={file.path} match={file.match} />
		{#if tallyTotal(commentTallies.get(file.path)) > 0}
			<span class="ml-auto shrink-0">
				<CommentBadge tally={commentTallies.get(file.path)} />
			</span>
		{/if}
	{/snippet}
</FindPalette>

<style>
.dot-slot {
	width: calc(3 * var(--u) / 2);
}

.dot {
	height: calc(3 * var(--u) / 2);
}
</style>
