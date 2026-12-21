<script lang="ts">
import type { DiffPreferences } from "../lib/diff-preferences.svelte.js";
import type { FileHistoryVisit } from "../lib/file-history-visit.svelte.js";
import type { VersionRead } from "../lib/file-version.svelte.js";
import type { ContentMode, ReviewFilter } from "../lib/types.js";
import DiffPanel from "./DiffPanel.svelte";

interface Props {
	visit: FileHistoryVisit;
	/** The read of the version on show, which the commit pane beside it shares. */
	read: VersionRead;
	repoPath: string;
	diffPreferences: DiffPreferences;
	reviewFilter: ReviewFilter;
	keysActive: boolean;
}

let {
	visit,
	read,
	repoPath,
	diffPreferences,
	reviewFilter,
	keysActive,
}: Props = $props();

// A version opens on the whole file, which is what the reader came to read.
let contentMode = $state<ContentMode>("full");
let panel = $state<DiffPanel | null>(null);
const files = $derived(read.content ? [...read.content.files] : []);

$effect(() => {
	const version = visit.version;
	if (version === null) return;

	const options = diffPreferences.requestOptions(contentMode);
	void read.read({ commit: version.commit, path: version.path }, options);
});

export function openFind() {
	panel?.openFind();
}
</script>

<!-- The file as one commit in its history left it, with that commit's change
     marked, in place of the diff the reader came from. -->
<DiffPanel
	bind:this={panel}
	{diffPreferences}
	{keysActive}
	fileDiffs={files}
	commitDetail={read.content?.detail ?? null}
	selectedPath={read.shown?.path ?? null}
	openAtLine={visit.version?.line ?? null}
	diffKind="commit"
	{repoPath}
	takesComments={false}
	{reviewFilter}
	{contentMode}
	oncontentmodechange={(mode) => (contentMode = mode)}
	loading={read.loading}
	loadError={read.error}
	onretry={() => void read.retry()}
	backLabel="Back to diff"
	onclose={() => void visit.backToDiff()}
	onopencredit={(author) => void visit.showLastChange(author)}
	onopenbefore={(author) => void visit.showBeforeChange(author)}
	onfilehistory={() =>
		visit.showsListedFile ? visit.close() : void visit.follow()}
	fileHistoryOpen={() => visit.showsListedFile}
/>
