<script lang="ts">
import Search from "@lucide/svelte/icons/search";
import type {
	CommitDetail,
	DiffStat,
	FileDiff,
	FileStatus,
	Thread,
} from "../../lib/command-replies.js";
import {
	type MessageMatch,
	messageMatches,
} from "../../lib/commit-message-find.js";
import type { Draft } from "../../lib/draft.svelte.js";
import type { FileKey } from "../../lib/files/file-status.js";
import { findScope } from "../../lib/find-scope.js";
import { onMac } from "../../lib/keyboard.js";
import {
	fileTalliesForOid,
	type TallyMap,
} from "../../lib/review/comment-tallies.js";
import type { ReviewComments } from "../../lib/review/review-comments.svelte.js";
import type { ThreadEditorSession } from "../../lib/review/review-editors.svelte.js";
import { RememberedScroll } from "../../lib/scroll/remembered-scroll.svelte.js";
import { shortOid } from "../../lib/short-oid.js";
import type { CommitNav, ReviewFilter } from "../../lib/types.js";
import Button from "../../lib/ui/Button.svelte";
import ChangedFileList from "../files/ChangedFileList.svelte";
import PaneFind from "../repo/PaneFind.svelte";
import CommitAuthor from "./CommitAuthor.svelte";
import CommitDetailToolbar from "./CommitDetailToolbar.svelte";
import CommitMessage from "./CommitMessage.svelte";
import CommitNotes from "./CommitNotes.svelte";

interface Props {
	commitDetail: CommitDetail;
	/** Whole-commit totals; null while they load (the bar shows the file count only). */
	stat?: DiffStat | null;
	fileDiffs: FileDiff[];
	selectedFile: string | null;
	onfileselect: (path: FileKey) => void;
	onclose: () => void;
	repoPath?: string;
	/** Presses for the history of a file the list shows. */
	onfilehistory?: (file: FileStatus) => void;
	/** Shows how a merge changed its files against one of its parents other
	 *  than the first. */
	oncompareparent?: (parentOid: string) => void;
	/** How far down the details of each commit were left. */
	scrollTops?: Map<string, number>;
	treeViewEnabled?: boolean;
	ontreeviewtoggle?: () => void;
	nav?: CommitNav | null;
	navigationNav?: CommitNav | null;
	/** Steps to the commit before or after this one. */
	onnavigate?: (oid: string) => void;
	/** Follows a link to a parent or a child. */
	onjump?: (oid: string) => void;
	/** False while the review panel holds the center, whose J and K move between threads. */
	pagerKeys?: boolean;
	// The shared comments store, threaded from RepoView so the commit-notes block
	// reads one source of truth.
	reviewComments?: ReviewComments;
	// Which threads the commit-notes block shows.
	reviewFilter: ReviewFilter;
	commentTallies: TallyMap;
	activeReviewId?: string | null;
	editorSessionForThread?: (thread: Thread) => ThreadEditorSession;
	editorDraftFor?: (
		reviewId: string | null,
		surface: string,
		target: string,
	) => Draft;
}

let {
	commitDetail,
	stat = null,
	fileDiffs,
	selectedFile,
	onfileselect,
	onclose,
	repoPath = "",
	onfilehistory,
	oncompareparent,
	scrollTops = new Map(),
	treeViewEnabled = false,
	ontreeviewtoggle,
	nav = null,
	navigationNav = nav,
	onnavigate,
	onjump,
	pagerKeys = true,
	reviewComments,
	reviewFilter,
	commentTallies,
	activeReviewId = null,
	editorSessionForThread,
	editorDraftFor,
}: Props = $props();

let message = $state<CommitMessage>();
let messageFind = $state<ReturnType<typeof PaneFind<MessageMatch>>>();

let scroller = $state<HTMLElement>();
const scroll = new RememberedScroll({
	shown: () => commitDetail.oid,
	ready: () => true,
	scroller: () => scroller,
	// svelte-ignore state_referenced_locally
	tops: scrollTops,
});

function openMessageFind() {
	messageFind?.openFind();
}

// Per-file comment counts for this commit's file list, keyed by the commit's
// own OID so the badge can never disagree with what the diff pane shows for the
// same file.
let fileCommentTallies = $derived(
	fileTalliesForOid(commentTallies, commitDetail.oid),
);

// Commit-level notes (anchor === null) for THIS commit, read from the shared
// rune. Whole-commit notes carry no anchor; they belong to the commit by
// commit_oid (plan §2).
let commitNotes = $derived(
	(reviewComments?.threads ?? []).filter(
		(t) => t.anchor === null && t.commit_oid === commitDetail.oid,
	),
);

// A merge's files changed against its first parent, as git shows a merge, and
// each later parent's changes open as a comparison with the merge. A stash's
// later parents hold the index and the untracked files it saved, which are no
// branch to compare with.
const laterParents = $derived(
	commitDetail.is_stash ? [] : commitDetail.parent_oids.slice(1),
);
</script>

{#snippet againstParent()}
	<div
		class="py-1 px-3 flex flex-wrap items-center gap-x-2 gap-y-1 text-small text-text-muted"
	>
		<p>
			Changes against the first parent,
			<span class="font-mono">{shortOid(commitDetail.parent_oids[0])}</span>
		</p>
		{#if oncompareparent}
			{#each laterParents as parentOid (parentOid)}
				<Button size="xs" onclick={() => oncompareparent(parentOid)}
					>Compare with
					<span class="font-mono">{shortOid(parentOid)}</span></Button
				>
			{/each}
		{/if}
	</div>
{/snippet}

<div
	data-testid="commit-detail"
	class="w-full min-w-0 flex flex-col h-full overflow-hidden bg-surface"
>
	<CommitDetailToolbar
		oid={commitDetail.oid}
		shortOid={commitDetail.short_oid}
		{onclose}
		{nav}
		{navigationNav}
		{onnavigate}
		{pagerKeys}
	>
		<Button
			icon
			size="sm"
			variant="ghost"
			aria-label="Find in commit message"
			tooltip={`Find in commit message (${onMac() ? "⌘" : "Ctrl+"}F)`}
			{@attach findScope(openMessageFind)}
			onclick={openMessageFind}
			><Search size={14} /></Button
		>
	</CommitDetailToolbar>

	{#key commitDetail.oid}
		<PaneFind
			bind:this={messageFind}
			placeholder="Find in commit message…"
			matches={(query) =>
				messageMatches(commitDetail.summary, commitDetail.body, query)}
			onclose={() => message?.focusMessage()}
		/>
	{/key}

	<!-- Scrollable content -->
	<div
		bind:this={scroller}
		onscroll={scroll.onscroll}
		class="flex-1 overflow-y-auto min-h-0"
	>
		<!-- Commit message -->
		<CommitMessage
			bind:this={message}
			onfind={openMessageFind}
			onclosefind={() => messageFind?.closeFind() ?? false}
			match={messageFind?.currentMatch()}
			summary={commitDetail.summary}
			body={commitDetail.body}
			oid={commitDetail.oid}
		/>

		<!-- Author + parent -->
		<CommitAuthor
			authorName={commitDetail.author_name}
			authorEmail={commitDetail.author_email}
			authorTimestamp={commitDetail.author_timestamp}
			parentOids={commitDetail.parent_oids}
			childOids={nav?.childOids ?? []}
			{onjump}
		/>

		<!-- Commit-level notes (whole-commit, anchor === null) -->
		<CommitNotes
			notes={commitNotes}
			{repoPath}
			commitOid={commitDetail.oid}
			{reviewFilter}
			{activeReviewId}
			batchHeld={(reviewComments?.activeReview?.pending_count ?? 0) > 0}
			{editorSessionForThread}
			{editorDraftFor}
		/>

		{#key commitDetail.oid}
			<ChangedFileList
				{fileDiffs}
				{stat}
				{selectedFile}
				{onfileselect}
				{treeViewEnabled}
				{ontreeviewtoggle}
				{repoPath}
				{onfilehistory}
				commentTallies={fileCommentTallies}
				basis={laterParents.length > 0 ? againstParent : undefined}
			/>
		{/key}
	</div>
</div>
