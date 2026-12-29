<script lang="ts">
import type { TrackedFile } from "../../lib/command-replies.js";
import { filePathText } from "../../lib/files/file-path.js";
import { type FileKey, fileKey } from "../../lib/files/file-status.js";
import {
	createFileFinder,
	type FinderPurpose,
} from "../../lib/repo/file-finder.js";
import type { FileTallies } from "../../lib/review/comment-tallies.js";
import { tallyInWords, tallyTotal } from "../../lib/review/review-filter.js";
import CommentBadge from "../CommentBadge.svelte";
import FindPalette from "../FindPalette.svelte";
import FilePathLabel from "./FilePathLabel.svelte";

interface Props {
	files: readonly TrackedFile[] | null;
	purpose: FinderPurpose;
	commentTallies: FileTallies;
	onselect: (path: FileKey) => void;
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
	const parts = [filePathText(file.path, file.path_bytes)];
	if (file.changed) parts.push("changed");

	const tally = commentTallies.get(fileKey(file));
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
	keyOf={fileKey}
	empty={files === null ? "Loading tracked files…" : "No tracked file matches"}
	{rowLabel}
	onchoose={(file) => onselect(fileKey(file))}
	oncancel={onclose}
>
	{#snippet row(file)}
		{@const tally = commentTallies.get(fileKey(file))}
		<FilePathLabel
			path={filePathText(file.path, file.path_bytes)}
			match={file.match}
		/>
		{#if tallyTotal(tally) > 0}
			<span class="shrink-0">
				<CommentBadge {tally} />
			</span>
		{/if}
		{#if file.changed}
			<span
				aria-hidden="true"
				class="dot rounded-full shrink-0 bg-accent"
			></span>
		{/if}
	{/snippet}
</FindPalette>

<style>
.dot {
	width: calc(3 * var(--u) / 2);
	height: calc(3 * var(--u) / 2);
}
</style>
