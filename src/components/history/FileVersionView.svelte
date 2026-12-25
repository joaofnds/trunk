<script lang="ts">
import { loadOf } from "../../lib/diff/diff-load.js";
import type { DiffPreferences } from "../../lib/diff/diff-preferences.svelte.js";
import {
	atTop,
	type ReadingAnchor,
} from "../../lib/diff/diff-reading-place.svelte.js";
import type { ContentMode } from "../../lib/files/diff-modes.js";
import { displayPath } from "../../lib/files/file-status.js";
import type { FileHistoryVisit } from "../../lib/history/file-history-visit.svelte.js";
import type { VersionRead } from "../../lib/history/file-version.svelte.js";
import type { ReviewFilter } from "../../lib/review/review-filter.js";
import DiffPanel from "../diff/DiffPanel.svelte";

interface Props {
	visit: FileHistoryVisit;
	/** The read of the version on show, which the commit pane beside it shares. */
	read: VersionRead;
	repoPath: string;
	diffPreferences: DiffPreferences;
	contentMode: ContentMode;
	oncontentmodechange: (mode: ContentMode) => void;
	/** Where the reader was in the version when they left it, for it to open
	 *  there again rather than at the line the version was opened for. */
	resumeAt: ReadingAnchor | null;
	reviewFilter: ReviewFilter;
	keysActive: boolean;
}

let {
	visit,
	read,
	repoPath,
	diffPreferences,
	contentMode,
	oncontentmodechange,
	resumeAt,
	reviewFilter,
	keysActive,
}: Props = $props();

let panel = $state<DiffPanel | null>(null);
const load = loadOf({
	read: () => read,
	contentMode: () => contentMode,
	retry: () => void read.retry(),
});
const openAt = $derived.by((): ReadingAnchor | null => {
	const version = visit.version;
	if (resumeAt !== null || version === null) return resumeAt;
	if (version.line === null) return null;

	const path = displayPath(version.path);
	return { ...atTop(), line: { path, oldLine: null, newLine: version.line } };
});

$effect(() => {
	const version = visit.version;
	if (version === null) return;

	const options = diffPreferences.requestOptions(contentMode);
	void read.read({ commit: version.commit, path: version.path }, options);
});

export function openFind() {
	panel?.openFind();
}

export function readingPlace(): ReadingAnchor | null {
	return panel?.readingPlace() ?? null;
}
</script>

<!-- The file as one commit in its history left it, with that commit's change
     marked, in place of the diff the reader came from. -->
<DiffPanel
	bind:this={panel}
	{diffPreferences}
	{keysActive}
	file={read.content?.file ?? null}
	commitDetail={read.content?.detail ?? null}
	selectedPath={read.shown?.path ?? null}
	{openAt}
	diffKind="commit"
	{repoPath}
	takesComments={false}
	{reviewFilter}
	{contentMode}
	{oncontentmodechange}
	{load}
	backLabel="Back to diff"
	onclose={() => void visit.backToDiff()}
	onopencredit={(author, shown) => void visit.showLastChange(author, shown)}
	onopenbefore={(author, shown) => void visit.showBeforeChange(author, shown)}
	onfilehistory={() =>
		visit.showsListedFile ? visit.close() : void visit.follow()}
	fileHistoryOpen={() => visit.showsListedFile}
/>
