<script lang="ts">
import Search from "@lucide/svelte/icons/search";
import type {
	CommitDetail,
	DiffStat,
	FileStatus,
} from "../../lib/command-replies.js";
import { unwrapped } from "../../lib/commit/commit-body-unwrap.js";
import {
	type MessageMatch,
	messageMatches,
} from "../../lib/commit/commit-message-find.js";
import type { FileKey } from "../../lib/files/file-status.js";
import { findScope } from "../../lib/find-scope.js";
import { itemAt } from "../../lib/item-at.js";
import { shortcutLabel } from "../../lib/keyboard.js";
import type { CommitSteps } from "../../lib/repo/commit-pager.js";
import { fileTalliesForOid } from "../../lib/review/comment-tallies.js";
import type { CommitReview } from "../../lib/review/commit-review.js";
import { RememberedScroll } from "../../lib/scroll/remembered-scroll.svelte.js";
import type { ScrollPlaces } from "../../lib/scroll/scroll-places.js";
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
	stat: DiffStat | null;
	files: readonly FileStatus[];
	selectedFile: FileKey | null;
	onfileselect: (path: FileKey) => void;
	onclose: () => void;
	repoPath: string;
	/** Null in a view that opens no file's history. */
	onfilehistory: ((file: FileStatus) => void) | null;
	/** Null in a view that shows no comparison. */
	oncompareparent: ((parentOid: string) => void) | null;
	scrollPlaces: ScrollPlaces;
	treeViewEnabled: boolean;
	ontreeviewtoggle: () => void;
	/** Null where the commit is shown apart from the history. */
	steps: CommitSteps | null;
	/** Null where there is no history to go to a parent or a child in. */
	onjump: ((oid: string) => void) | null;
	review: CommitReview;
}

const {
	commitDetail,
	stat,
	files,
	selectedFile,
	onfileselect,
	onclose,
	repoPath,
	onfilehistory,
	oncompareparent,
	scrollPlaces,
	treeViewEnabled,
	ontreeviewtoggle,
	steps,
	onjump,
	review,
}: Props = $props();

const shownMessage = $derived({
	summary: commitDetail.summary,
	body: commitDetail.body && unwrapped(commitDetail.body),
});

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

const fileCommentTallies = $derived(
	fileTalliesForOid(review.tallies.byFile, commitDetail.oid),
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
		{steps}
	>
		<Button
			icon
			size="sm"
			variant="ghost"
			aria-label="Find in commit message"
			tooltip="Find in commit message ({shortcutLabel("F")})"
			{@attach findScope(openMessageFind)}
			onclick={openMessageFind}
			><Search /></Button
		>
	</CommitDetailToolbar>

	{#key commitDetail.oid}
		<PaneFind
			bind:this={messageFind}
			placeholder="Find in commit message…"
			matches={(text) => messageMatches(shownMessage, text)}
			onmatch={() => message?.revealMatch()}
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
			summary={shownMessage.summary}
			body={shownMessage.body}
			oid={commitDetail.oid}
		/>

		<CommitAuthor
			authorName={commitDetail.author_name}
			authorEmail={commitDetail.author_email}
			authorTimestamp={commitDetail.author_timestamp}
			parentOids={commitDetail.parent_oids}
			childOids={steps?.shown?.childOids ?? []}
			{onjump}
		/>

		<CommitNotes {repoPath} commitOid={commitDetail.oid} {review} />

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
