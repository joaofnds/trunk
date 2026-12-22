<script lang="ts">
// The changed-first fuzzy file finder (D11, plan §3). It is how a user reaches a
// file no pending change touches, which is the entry point Trunk has never had.
//
// The source list is the backend's tracked-file enumeration, so untracked and
// ignored files cannot appear here at all. The finder never reads the filesystem
// itself; picking a row reports the path and the host opens it.

import type { TrackedFile } from "../lib/command-replies.js";
import { createFileFinder, type FinderPurpose } from "../lib/file-finder.js";
import { tallyBreakdown, tallyEntries } from "../lib/review-filter.js";
import type { ReviewTally } from "../lib/types.js";
import CommentBadge from "./CommentBadge.svelte";
import FilePathLabel from "./FilePathLabel.svelte";
import FindPalette from "./FindPalette.svelte";

interface Props {
	files: TrackedFile[] | null;
	purpose: FinderPurpose;
	// How many current-file comments each path already carries, so a user sees
	// where the discussion already is before opening anything.
	commentCounts?: Map<string, number>;
	commentTallies?: Map<string, ReviewTally>;
	onselect: (path: string) => void;
	onclose: () => void;
}

let {
	files,
	purpose,
	commentCounts = new Map<string, number>(),
	commentTallies = new Map<string, ReviewTally>(),
	onselect,
	onclose,
}: Props = $props();

const WORDS: Record<
	FinderPurpose,
	{ title: string; label: string; placeholder: string }
> = {
	comment: {
		title: "Comment on a file",
		label: "Find a tracked file to comment on",
		placeholder: "Comment on a file…",
	},
	history: {
		title: "File history",
		label: "Find a tracked file to see its history",
		placeholder: "Find a file's history…",
	},
};

const words = $derived(WORDS[purpose]);
const findFiles = $derived(createFileFinder(files ?? []));

function rowLabel(file: TrackedFile): string {
	const parts = [file.path];
	if (file.changed) parts.push("changed");

	const count = commentCounts.get(file.path) ?? 0;
	if (count > 0) {
		parts.push(`${count} comment${count === 1 ? "" : "s"}`);
		const breakdown = tallyBreakdown(
			tallyEntries(commentTallies.get(file.path)),
		);
		if (breakdown) parts.push(breakdown);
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
		{#if (commentCounts.get(file.path) ?? 0) > 0}
			<span class="ml-auto shrink-0">
				<CommentBadge
					count={commentCounts.get(file.path) ?? 0}
					tally={commentTallies.get(file.path)}
				/>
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
