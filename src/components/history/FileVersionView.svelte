<script lang="ts">
import type { DiffPreferences } from "../../lib/diff/diff-preferences.svelte.js";
import {
	atTop,
	type ReadingAnchor,
} from "../../lib/diff/diff-reading-place.svelte.js";
import type { VersionRead } from "../../lib/diff/file-version.svelte.js";
import { NoReview } from "../../lib/diff/no-review.js";
import type { ContentMode } from "../../lib/files/diff-modes.js";
import { displayPath } from "../../lib/files/file-status.js";
import type { DiffHistory } from "../../lib/history/diff-history.js";
import type { FileHistoryVisit } from "../../lib/history/file-history-visit.svelte.js";
import DiffPanel from "../diff/DiffPanel.svelte";

interface Props {
	visit: FileHistoryVisit;
	read: VersionRead;
	repoPath: string;
	diffPreferences: DiffPreferences;
	contentMode: ContentMode;
	oncontentmodechange: (mode: ContentMode) => void;
	resumeAt: ReadingAnchor | null;
	keysActive: boolean;
}

const {
	visit,
	read,
	repoPath,
	diffPreferences,
	contentMode,
	oncontentmodechange,
	resumeAt,
	keysActive,
}: Props = $props();

const noReview = new NoReview();
let panel = $state<DiffPanel | null>(null);
const history: DiffHistory = {
	showLines: null,
	showLastChange: (author, shown) => void visit.showLastChange(author, shown),
	showBeforeChange: (author, shown) =>
		void visit.showBeforeChange(author, shown),
	toggle: () => {
		if (visit.showsListedFile) visit.close();
		else void visit.follow();
	},
	shows: () => visit.showsListedFile,
};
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

<DiffPanel
	bind:this={panel}
	{diffPreferences}
	{keysActive}
	diff={read}
	{openAt}
	{repoPath}
	review={noReview}
	workingTree={null}
	{contentMode}
	{oncontentmodechange}
	backLabel="Back to Diff"
	onclose={() => void visit.backToDiff()}
	{history}
/>
