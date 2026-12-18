<script lang="ts">
import type { DiffPreferences } from "../lib/diff-preferences.svelte.js";
import type { FileHistoryVisit } from "../lib/file-history-visit.svelte.js";
import { type FileVersions, VersionRead } from "../lib/file-version.svelte.js";
import type { ContentMode, ReviewFilter } from "../lib/types.js";
import DiffPanel from "./DiffPanel.svelte";
import VersionCommit from "./VersionCommit.svelte";
import VersionFiles from "./VersionFiles.svelte";

interface Props {
	visit: FileHistoryVisit;
	versions: FileVersions;
	repoPath: string;
	diffPreferences: DiffPreferences;
	reviewFilter: ReviewFilter;
	keysActive: boolean;
	/** Shows the commit the version comes from in the graph. */
	onshowcommit: (commit: string) => void;
}

let {
	visit,
	versions,
	repoPath,
	diffPreferences,
	reviewFilter,
	keysActive,
	onshowcommit,
}: Props = $props();

const read = $derived(new VersionRead({ versions }));
// A version opens on the whole file, which is what the reader came to read.
let contentMode = $state<ContentMode>("full");
let panel = $state<DiffPanel | null>(null);
// The message stays folded or open from one version to the next, as the reader
// left it.
let messageOpen = $state(true);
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
	onbeforechange={(author) => void visit.beforeChange(author)}
>
	{#snippet lead()}
		{@const detail = read.content?.detail}
		{#if detail}
			<VersionCommit
				{detail}
				bind:open={messageOpen}
				onshowcommit={() => onshowcommit(detail.oid)}
			/>
		{/if}
		<VersionFiles {visit} />
	{/snippet}
</DiffPanel>
