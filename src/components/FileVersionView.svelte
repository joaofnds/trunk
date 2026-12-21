<script lang="ts">
import type { DiffPreferences } from "../lib/diff-preferences.svelte.js";
import type { FileHistoryVisit } from "../lib/file-history-visit.svelte.js";
import { splitFilePath } from "../lib/file-path.js";
import { displayPath } from "../lib/file-status.js";
import type { VersionRead } from "../lib/file-version.svelte.js";
import type { ContentMode, ReviewFilter } from "../lib/types.js";
import DiffPanel from "./DiffPanel.svelte";
import type { FollowFile } from "./diff/DiffToolbar.svelte";
import VersionCommit from "./VersionCommit.svelte";
import VersionFiles from "./VersionFiles.svelte";

interface Props {
	visit: FileHistoryVisit;
	/** The read of the version on show, which the commit pane beside it shares. */
	read: VersionRead;
	repoPath: string;
	diffPreferences: DiffPreferences;
	reviewFilter: ReviewFilter;
	keysActive: boolean;
	/** Shows the commit the version comes from in the graph, where a graph can
	 *  show it. */
	onshowcommit?: (commit: string) => void;
}

let {
	visit,
	read,
	repoPath,
	diffPreferences,
	reviewFilter,
	keysActive,
	onshowcommit,
}: Props = $props();

// A version opens on the whole file, which is what the reader came to read.
let contentMode = $state<ContentMode>("full");
let panel = $state<DiffPanel | null>(null);
// The message stays folded or open from one version to the next, as the reader
// left it.
let messageOpen = $state(true);
const files = $derived(read.content ? [...read.content.files] : []);
/** Where the version shows another file of its commit than the history lists,
 *  the way into that file's own history from this commit. */
const followFile = $derived.by((): FollowFile | null => {
	const version = visit.version;
	if (version === null || visit.showsListedFile) return null;

	const { name } = splitFilePath(displayPath(version.path));
	return {
		title: `Follow ${name} from ${version.commit.slice(0, 7)}`,
		onfollow: () => void visit.follow(),
	};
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
	onfilehistory={() => visit.close()}
	fileHistoryOpen={() => visit.showsListedFile}
	{followFile}
>
	{#snippet lead()}
		{@const detail = read.content?.detail}
		{#if detail}
			<VersionCommit
				{detail}
				bind:open={messageOpen}
				onshowcommit={onshowcommit && (() => onshowcommit(detail.oid))}
			/>
		{/if}
		<VersionFiles {visit} />
	{/snippet}
</DiffPanel>
