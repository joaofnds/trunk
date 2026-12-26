<script lang="ts">
import Search from "@lucide/svelte/icons/search";
import type {
	CommitDetail,
	DiffStat,
	FileStatus,
	ReviewId,
	Thread,
} from "../../lib/command-replies.js";
import {
	type MessageMatch,
	messageMatches,
} from "../../lib/commit-message-find.js";
import type { DraftText } from "../../lib/draft-text.svelte.js";
import type { FileKey } from "../../lib/files/file-status.js";
import { findScope } from "../../lib/find-scope.js";
import { itemAt } from "../../lib/item-at.js";
import { shortcutLabel } from "../../lib/keyboard.js";
import type { CommitPager } from "../../lib/repo/commit-pager.js";
import { holdsBatch } from "../../lib/review/batch.js";
import { notesOnCommit } from "../../lib/review/comment-matching.js";
import {
	fileTalliesForOid,
	type TallyMap,
} from "../../lib/review/comment-tallies.js";
import type { ReviewComments } from "../../lib/review/review-comments.svelte.js";
import type { ThreadEditorSession } from "../../lib/review/review-editors.svelte.js";
import type { ReviewFilter } from "../../lib/review/review-filter.js";
import { RememberedScroll } from "../../lib/scroll/remembered-scroll.svelte.js";
import { ScrollPlaces } from "../../lib/scroll/scroll-places.js";
import { shortOid } from "../../lib/short-oid.js";
import Button from "../../lib/ui/Button.svelte";
import ChangedFileList from "../files/ChangedFileList.svelte";
import PaneFind from "../PaneFind.svelte";
import CommitAuthor from "./CommitAuthor.svelte";
import CommitDetailToolbar from "./CommitDetailToolbar.svelte";
import CommitMessage from "./CommitMessage.svelte";
import CommitNotes from "./CommitNotes.svelte";

interface Props {
	commitDetail: CommitDetail;
	stat?: DiffStat | null;
	files: readonly FileStatus[];
	selectedFile: FileKey | null;
	onfileselect: (path: FileKey) => void;
	onclose: () => void;
	repoPath: string;
	onfilehistory?: (file: FileStatus) => void;
	oncompareparent?: (parentOid: string) => void;
	scrollPlaces?: ScrollPlaces;
	treeViewEnabled: boolean;
	ontreeviewtoggle: () => void;
	pager?: CommitPager | null;
	stepFrom?: CommitPager | null;
	onnavigate?: (oid: string) => void;
	onjump?: (oid: string) => void;
	pagerKeys?: boolean;
	reviewComments: Pick<ReviewComments, "threads" | "activeReview">;
	reviewFilter: ReviewFilter;
	commentTallies: TallyMap;
	activeReviewId: ReviewId | null;
	editorSessionForThread: (thread: Thread) => ThreadEditorSession;
	editorDraftFor: (
		reviewId: ReviewId | null,
		labels: { readonly surface: string; readonly target: string },
	) => DraftText;
}

let {
	commitDetail,
	stat = null,
	files,
	selectedFile,
	onfileselect,
	onclose,
	repoPath,
	onfilehistory,
	oncompareparent,
	scrollPlaces = new ScrollPlaces(),
	treeViewEnabled,
	ontreeviewtoggle,
	pager = null,
	stepFrom = null,
	onnavigate,
	onjump,
	pagerKeys = true,
	reviewComments,
	reviewFilter,
	commentTallies,
	activeReviewId,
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
	places: () => scrollPlaces,
});

function openMessageFind() {
	messageFind?.openFind();
}

let fileCommentTallies = $derived(
	fileTalliesForOid(commentTallies, commitDetail.oid),
);

let commitNotes = $derived(
	notesOnCommit(reviewComments.threads, commitDetail.oid),
);

// A stash's later parents hold the index and the untracked files it saved, which are no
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
			<span class="font-mono"
				>{shortOid(itemAt(commitDetail.parent_oids, 0))}</span
			>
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
		{pager}
		{stepFrom}
		{onnavigate}
		{pagerKeys}
	>
		<Button
			icon
			size="sm"
			variant="ghost"
			aria-label="Find in commit message"
			tooltip="Find in commit message ({shortcutLabel("F")})"
			{@attach findScope(openMessageFind)}
			onclick={openMessageFind}
			><Search size={14} /></Button
		>
	</CommitDetailToolbar>

	{#key commitDetail.oid}
		<PaneFind
			bind:this={messageFind}
			placeholder="Find in commit message…"
			matches={(query) => messageMatches(commitDetail, query)}
			onclose={() => message?.focusMessage()}
		/>
	{/key}

	<div
		bind:this={scroller}
		onscroll={scroll.onscroll}
		class="flex-1 overflow-y-auto min-h-0"
		data-testid="commit-detail-content"
	>
		<CommitMessage
			bind:this={message}
			onfind={openMessageFind}
			onclosefind={() => messageFind?.closeFind() ?? false}
			match={messageFind?.currentMatch()}
			summary={commitDetail.summary}
			body={commitDetail.body}
			oid={commitDetail.oid}
		/>

		<CommitAuthor
			authorName={commitDetail.author_name}
			authorEmail={commitDetail.author_email}
			authorTimestamp={commitDetail.author_timestamp}
			parentOids={commitDetail.parent_oids}
			childOids={pager?.childOids ?? []}
			{onjump}
		/>

		<CommitNotes
			notes={commitNotes}
			{repoPath}
			commitOid={commitDetail.oid}
			{reviewFilter}
			{activeReviewId}
			batchHeld={holdsBatch(reviewComments.activeReview)}
			{editorSessionForThread}
			{editorDraftFor}
		/>

		{#key commitDetail.oid}
			<ChangedFileList
				{files}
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
