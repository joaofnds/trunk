<script lang="ts">
import MessageSquare from "@lucide/svelte/icons/message-square";
import { untrack } from "svelte";
import { copyText } from "../../lib/clipboard.js";
import type { Anchor, Review } from "../../lib/command-replies.js";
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
	type ReviewComposerCapture,
	type ReviewComposerSession,
} from "../../lib/review-editors.svelte.js";
import type { Delivery } from "../../lib/types.js";
import { registerUpdateBlocker } from "../../lib/updates-context.js";
import ComposerFrame from "../review/ComposerFrame.svelte";

interface Props {
	/** What the comment is about, taken once as the composer opens. */
	captured: ReviewComposerCapture;
	/** The lines of a file opened whole, in place of an anchor. The backend reads
	 *  them out of the file at submit and stores the block it found, since a
	 *  block sent from here could disagree with it. */
	currentFile?: { filePath: string; startLine: number; endLine: number };
	/** Finds the commit the comment points at, at submit so that opening the
	 *  composer waits for no snapshot. Null leaves the draft unsent. */
	resolveCommitOid?: () => Promise<string | null>;
	repoPath: string;
	onclose: () => void;
	/** Whether the host stretches the range on a shift-click on a line number. */
	extendable?: boolean;
	placement?: ComposerPlacement;
	/** Whether the view behind the editor takes comments. A draft kept from one
	 *  that did stays, and cannot be submitted. */
	canSubmit?: boolean;
	/** The review active when this composer was opened. */
	originatingReviewId?: string | null;
	/** The review currently active in the host. */
	activeReviewId?: string | null;
	/** The draft and its submission, which outlive the composer. */
	composerSession: ReviewComposerSession;
	/** The active review's id, title and held count, null while the host has
	 *  not read them. */
	activeReview?: Pick<Review, "id" | "title" | "pending_count"> | null;
}

let {
	captured,
	currentFile,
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

const composerDraft = $derived(composerSession.draft);
const submitting = $derived(composerSession.submitting);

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
	const session = composerSession;
	const path = repoPath;
	untrack(async () => {
		const anchor = captured.anchor;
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

const wholeFile = $derived(captured.wholeFile === true);

const reviewMatches = $derived(originatingReviewId === activeReviewId);
const batchHeld = $derived((activeReview?.pending_count ?? 0) > 0);
const submitDisabled = $derived(
	!canSubmit ||
		!reviewMatches ||
		composerDraft.text.trim() === "" ||
		submitting,
);

function scheduleDraftSave() {
	const session = composerSession;
	session.markAutosavePending();
	armDraftSave(session);
}

// Rendered Markdown can move the editor once its rows arrive. The session
// carries the pending edit, and its next visible editor resumes the debounce.
$effect(() => {
	const session = composerSession;
	if (session.restoreSettled && session.autosavePending) armDraftSave(session);
});

function armDraftSave(session: ReviewComposerSession) {
	draftSave.arm(() => {
		if (session === composerSession) void persistDraft(session);
	}, DRAFT_DEBOUNCE_MS);
}

function persistDraft(session: ReviewComposerSession) {
	// Never write before the restore has landed: an empty autosave racing the
	// read would erase the draft it is about to restore.
	if (!session.restoreSettled) return;

	const path = repoPath;
	const text = session.draft.text;
	const { anchor } = captured;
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
	const submittedCaptured = captured;
	const submittedWholeFile = wholeFile;
	const submittedCurrentFile = currentFile;
	const submittedResolveCommitOid = resolveCommitOid;
	const submittedComposerSession = composerSession;
	const submittedReviewId = originatingReviewId;
	const submittedRepoPath = repoPath;
	const submittedOnClose = onclose;
	if (submitDisabled) return;

	submittedComposerSession.setBusy(action);
	await settleDraftSave(submittedComposerSession);
	try {
		if (submittedReviewId !== activeReviewId) return;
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
	const session = composerSession;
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

/** Asks before the host closes a comment with text in it, and discards the text
 *  once the user agrees. */
export async function confirmDiscardIfDirty(): Promise<boolean> {
	if (submitting) return false;
	const session = composerSession;
	const revision = session.draft.revision;
	const path = repoPath;
	if (!session.draft.valid) return true;

	const discard = await askToDiscardComment();
	if (
		!discard ||
		session !== composerSession ||
		session.draft.revision !== revision
	)
		return false;
	await discardDraft(session, path);
	return session === composerSession && session.draft.revision === revision;
}

registerUpdateBlocker(() =>
	!composerSession.restoreSettled || submitting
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
	busy={composerSession.busy}
	submitLabel={batchHeld ? "Add to batch" : "Add comment"}
	{submitDisabled}
	onsubmit={() => void handleSubmit(batchHeld ? "hold" : "send", "submit")}
	onhold={batchHeld ? undefined : () => void handleSubmit("hold", "hold")}
	oncancel={handleCancel}
	oninput={scheduleDraftSave}
>
	{#snippet heading()}
		<MessageSquare size={12} class="shrink-0 text-accent" aria-hidden="true" />
		{#if captured.wholeFile}
			<span
				title="Lines {captured.anchor.start_line}-{captured.anchor.end_line}"
				>Comment on this file</span
			>
		{:else}
			{rangeHeading(captured.anchor.start_line, captured.anchor.end_line)}
		{/if}
	{/snippet}
</ComposerFrame>
