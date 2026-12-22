<script lang="ts">
import MessageSquare from "@lucide/svelte/icons/message-square";
import { untrack } from "svelte";
import { copyText } from "../../lib/clipboard.js";
import type { Anchor, FileDiff, Review } from "../../lib/command-replies.js";
import { buildDiffAnchor } from "../../lib/diff-anchor.js";
import type { ComposerPlacement } from "../../lib/diff-rows.js";
import { reportErrorToast } from "../../lib/error-report.js";
import { safeInvoke } from "../../lib/invoke.js";
import { createOwnedTimer } from "../../lib/owned-timer.js";
import {
	askToDiscardComment,
	deleteDraft,
	getDraft,
	saveDraft,
} from "../../lib/review-comment-actions.js";
import {
	type CommentAction,
	createReviewComposerSession,
	type ReviewComposerSession,
} from "../../lib/review-editors.svelte.js";
import type { Delivery } from "../../lib/types.js";
import { registerUpdateBlocker } from "../../lib/updates-context.js";
import ComposerFrame from "../review/ComposerFrame.svelte";

interface Props {
	// Diff path passes file/hunkIdx/selectedLineIndices and the composer derives
	// the captured result via buildDiffAnchor. The full-file host instead injects
	// a pre-built `captured` result (from buildFullFileAnchor) and omits the three
	// diff-path props. Exactly one of the two contracts is satisfied by the caller.
	captured?: { anchor: Anchor; cachedExcerpt: string; wholeFile?: boolean };
	// The current-file contract, exclusive with the other two. A current-file
	// thread pins the file's own content, so it carries no anchor and no commit
	// oid: the backend reads the range out of the file at submit and stores the
	// block it found. Sending a block from here would let the two disagree.
	currentFile?: { filePath: string; startLine: number; endLine: number };
	file?: FileDiff;
	hunkIdx?: number;
	selectedLineIndices?: Set<number>;
	commitOid: string;
	// Deferred commit_oid resolver, which fixed a lag. When present, submit calls it
	// to get the anchor's real commit_oid — for the working tree this starts the
	// session and creates/reuses the snapshot commit, work kept OFF the open path so
	// the composer appears instantly. Returns null on failure (submit aborts, draft
	// kept). When absent, the anchor's own commit_oid is used as-is.
	resolveCommitOid?: () => Promise<string | null>;
	repoPath: string;
	onclose: () => void;
	/** Whether the host stretches the range on a shift-click on a line number. */
	extendable?: boolean;
	placement?: ComposerPlacement;
	/** Whether the view behind the editor takes comments. A retained draft stays mounted where it does not, but cannot be submitted. */
	canSubmit?: boolean;
	/** The review active when this composer was opened. */
	originatingReviewId?: string | null;
	/** The review currently active in the host. */
	activeReviewId?: string | null;
	/** Repository-tab-owned submission latch that survives conditional mounts. */
	composerSession?: ReviewComposerSession;
	/** The active review's id, title and held count, null while the host has
	 *  not read them. */
	activeReview?: Pick<Review, "id" | "title" | "pending_count"> | null;
}

let {
	captured,
	currentFile,
	file,
	hunkIdx,
	selectedLineIndices,
	commitOid,
	resolveCommitOid,
	repoPath,
	onclose,
	canSubmit = true,
	originatingReviewId = null,
	activeReviewId = null,
	composerSession,
	activeReview = null,
	extendable = false,
	placement = "row",
}: Props = $props();

const localSession = createReviewComposerSession();
const activeSession = $derived(composerSession ?? localSession);
const composerDraft = $derived(activeSession.draft);
const submitting = $derived(activeSession.submitting);

function anchorsEqual(left: Anchor | null, right: Anchor | null): boolean {
	return (
		left?.commit_oid === right?.commit_oid &&
		left?.file_path === right?.file_path &&
		left?.source === right?.source &&
		left?.side === right?.side &&
		left?.start_line === right?.start_line &&
		left?.end_line === right?.end_line
	);
}

$effect(() => {
	const session = activeSession;
	const path = repoPath;
	untrack(async () => {
		const anchor = capturedResult.anchor;
		const aboutWholeFile = wholeFile;
		try {
			await session.restoreDraft(async () => {
				const draft = await getDraft(path);
				if (!draft || !anchorsEqual(draft.anchor, anchor)) return null;
				if (draft.whole_file !== aboutWholeFile) return null;
				return draft.text;
			});
		} catch (error) {
			reportErrorToast(error, "Restore draft failed");
		}
	});
});

const DRAFT_DEBOUNCE_MS = 300;
const draftSave = createOwnedTimer();

// The capture-time adapter is the single source of truth for both the persisted
// range (start_line..end_line) and the excerpt. When the host injects a captured
// result (full-file path) use it directly; otherwise derive it from the diff-path
// props. The diff-path caller (DiffPanel.svelte) guards composerOpen &&
// composerFile && composerHunkIdx !== null before mounting, so the three optional
// props are always defined on that path; the throw branch documents the contract
// rather than handling a reachable case.
function deriveDiffCapture(): { anchor: Anchor; cachedExcerpt: string } {
	if (
		file === undefined ||
		hunkIdx === undefined ||
		selectedLineIndices === undefined
	) {
		throw new Error(
			"CommentComposer: diff-path props missing, so the caller broke its contract",
		);
	}
	return buildDiffAnchor(commitOid, file, hunkIdx, selectedLineIndices);
}
const capturedResult = $derived(captured ?? deriveDiffCapture());
const wholeFile = $derived(captured?.wholeFile === true);

const reviewMatches = $derived(originatingReviewId === activeReviewId);
const batchHeld = $derived((activeReview?.pending_count ?? 0) > 0);
const submitDisabled = $derived(
	!canSubmit ||
		!reviewMatches ||
		composerDraft.text.trim() === "" ||
		submitting,
);

function scheduleDraftSave() {
	const session = activeSession;
	session.markAutosavePending();
	armDraftSave(session);
}

// Rendered Markdown can move the editor once its rows arrive. The session
// carries the pending edit, and its next visible editor resumes the debounce.
$effect(() => {
	const session = activeSession;
	if (session.restoreSettled && session.autosavePending) armDraftSave(session);
});

function armDraftSave(session: ReviewComposerSession) {
	draftSave.arm(() => {
		if (session === activeSession) void persistDraft(session);
	}, DRAFT_DEBOUNCE_MS);
}

function persistDraft(session: ReviewComposerSession) {
	// Never write before the restore has landed: an empty autosave racing the
	// read would erase the draft it is about to restore.
	if (!session.restoreSettled) return;

	const path = repoPath;
	const text = session.draft.text;
	const { anchor } = capturedResult;
	const aboutWholeFile = wholeFile;
	return session.writeAutosave(() =>
		saveDraft(path, text, anchor, aboutWholeFile).catch((e) =>
			reportErrorToast(e, "Save draft failed"),
		),
	);
}

function settleDraftSave(session: ReviewComposerSession) {
	draftSave.cancel();
	return session.settleAutosave();
}

async function discardDraft(session: ReviewComposerSession, path: string) {
	await settleDraftSave(session);
	try {
		await deleteDraft(path);
	} catch (e) {
		reportErrorToast(e, "Discard draft failed");
	}
}

async function handleSubmit(delivery: Delivery, action: CommentAction) {
	const submittedDraft = composerDraft;
	const submittedText = composerDraft.text;
	const submittedRevision = submittedDraft.revision;
	const submittedCaptured = capturedResult;
	const submittedWholeFile = wholeFile;
	const submittedCurrentFile = currentFile;
	const submittedResolveCommitOid = resolveCommitOid;
	const submittedComposerSession = activeSession;
	const submittedReviewId = originatingReviewId;
	const submittedRepoPath = repoPath;
	const submittedOnClose = onclose;
	if (submitDisabled) return;

	submittedComposerSession.setBusy(action);
	await settleDraftSave(submittedComposerSession);
	try {
		if (submittedReviewId !== activeReviewId) return;
		// Resolve the anchor's commit_oid now (deferred from open): for the working
		// tree this starts the session + creates/reuses the snapshot. Null = failure
		// (a toast already fired); keep the composer + draft open so nothing is lost.
		if (submittedCurrentFile) {
			await safeInvoke("add_current_file_thread", {
				path: submittedRepoPath,
				filePath: submittedCurrentFile.filePath,
				startLine: submittedCurrentFile.startLine,
				endLine: submittedCurrentFile.endLine,
				text: submittedText,
				delivery,
				wholeFile: submittedWholeFile,
			});
		} else {
			let anchor = submittedCaptured.anchor;
			if (submittedResolveCommitOid) {
				const oid = await submittedResolveCommitOid();
				if (oid === null) return;
				if (submittedReviewId !== activeReviewId) return;
				anchor = { ...anchor, commit_oid: oid };
			}
			await safeInvoke("add_thread", {
				path: submittedRepoPath,
				text: submittedText,
				anchor,
				cachedExcerpt: submittedCaptured.cachedExcerpt,
				delivery,
				wholeFile: submittedWholeFile,
			});
		}
	} catch (e) {
		reportErrorToast(e, "Add comment failed");
		return;
	} finally {
		submittedComposerSession.setBusy(null);
	}
	if (submittedDraft.revision === submittedRevision) {
		submittedDraft.close();
		submittedOnClose();
	}
}

// Cancelling abandons the draft, so the row goes with it — otherwise the next
// composer reopens with text the user already chose to discard.
async function handleCancel() {
	if (submitting) return;
	const session = activeSession;
	const draft = session.draft;
	const revision = draft.revision;
	const close = onclose;
	const path = repoPath;
	session.setBusy("cancel");
	try {
		await discardDraft(session, path);
		if (draft.revision !== revision) return;
		draft.close();
		close();
	} finally {
		session.setBusy(null);
	}
}

function rangeHeading(start: number, end: number): string {
	return start === end
		? `Comment on line ${start}`
		: `Comments on lines ${start}-${end}`;
}

// Instance method the host (DiffPanel) calls before switching the selection to a
// new range. Confirms only when the draft is dirty (non-empty); an empty draft
// switches silently. Mirrors DiffPanel.handleDiscardLines' confirm pattern.
export async function confirmDiscardIfDirty(): Promise<boolean> {
	if (submitting) return false;
	const session = activeSession;
	const revision = session.draft.revision;
	const path = repoPath;
	if (!session.draft.valid) return true;

	const discard = await askToDiscardComment();
	if (
		!discard ||
		session !== activeSession ||
		session.draft.revision !== revision
	)
		return false;
	await discardDraft(session, path);
	return session === activeSession && session.draft.revision === revision;
}
registerUpdateBlocker(() =>
	!activeSession.restoreSettled || submitting
		? "Wait for the comment draft to finish loading or saving."
		: null,
);
</script>

<ComposerFrame
	{activeReview}
	{activeReviewId}
	oncopyreviewid={copyText}
	placeholder="Leave a comment… Markdown supported"
	newReviewName="a new review"
	editorVariant={placement === "row" ? "fill" : "footer"}
	extendHint={placement === "row" && extendable}
	bind:text={composerDraft.text}
	busy={activeSession.busy}
	submitLabel={batchHeld ? "Add to batch" : "Add comment"}
	{submitDisabled}
	onsubmit={() => void handleSubmit(batchHeld ? "hold" : "send", "submit")}
	onhold={batchHeld ? undefined : () => void handleSubmit("hold", "hold")}
	oncancel={handleCancel}
	oninput={scheduleDraftSave}
>
	{#snippet heading()}
		<MessageSquare size={12} class="shrink-0 text-accent" aria-hidden="true" />
		{#if captured?.wholeFile}
			<span
				title="Lines {capturedResult.anchor.start_line}-{capturedResult.anchor
					.end_line}"
				>Comment on this file</span
			>
		{:else}
			{rangeHeading(
				capturedResult.anchor.start_line,
				capturedResult.anchor.end_line,
			)}
		{/if}
	{/snippet}
</ComposerFrame>
