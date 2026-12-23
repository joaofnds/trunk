<script lang="ts">
import MessageSquare from "@lucide/svelte/icons/message-square";
import { untrack } from "svelte";
import { copyText } from "../../lib/clipboard.js";
import type { Delivery } from "../../lib/command-arguments.js";
import type { Review } from "../../lib/command-replies.js";
import type { SendAction } from "../../lib/draft.svelte.js";
import { reportErrorToast } from "../../lib/error-report.js";
import { createOwnedTimer } from "../../lib/owned-timer.js";
import type { ComposerPlacement } from "../../lib/review/composer-place.js";
import {
	addCurrentFileThread,
	addThread,
	type CurrentFileLines,
	deleteDraft,
	getDraft,
	saveDraft,
} from "../../lib/review/review-comment-actions.js";
import {
	isDraftOn,
	type ReviewComposerCapture,
	type ReviewComposerSession,
} from "../../lib/review/review-composer.svelte.js";
import { registerUpdateBlocker } from "../../lib/updates/updates-context.js";
import ComposerFrame from "../review/ComposerFrame.svelte";

interface Props {
	/** What the comment is about, taken once as the composer opens. */
	captured: ReviewComposerCapture;
	/** What the comment is about in place of an anchor, on a file opened whole. */
	currentFile?: CurrentFileLines;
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

const draft = $derived(composerSession.draft);
const submitting = $derived(composerSession.submitting);
const wholeFile = $derived(captured.wholeFile);

$effect(() => {
	const session = composerSession;
	const path = repoPath;
	untrack(() => restoreDraft(session, path));
});

async function restoreDraft(session: ReviewComposerSession, path: string) {
	const about = captured;
	try {
		await session.restoreDraft(async () => {
			const saved = await getDraft(path);
			return saved && isDraftOn(saved, about) ? saved.text : null;
		});
	} catch (error) {
		reportErrorToast(error, "Restore draft failed");
	}
}

const DRAFT_DEBOUNCE_MS = 300;
const draftSave = createOwnedTimer();

const reviewMatches = $derived(originatingReviewId === activeReviewId);
const batchHeld = $derived((activeReview?.pending_count ?? 0) > 0);
const submitDisabled = $derived(
	!canSubmit || !reviewMatches || !draft.valid || submitting,
);

function scheduleDraftSave() {
	composerSession.markAutosavePending();
	armDraftSave(composerSession);
}

// Rendered Markdown can move the editor once its rows arrive. The session
// carries the pending edit, and its next visible editor resumes the debounce.
$effect(() => {
	const session = composerSession;
	if (session.restoreSettled && session.autosavePending) armDraftSave(session);
});

function armDraftSave(session: ReviewComposerSession) {
	draftSave.arm(() => {
		if (session === composerSession) persistDraft(session);
	}, DRAFT_DEBOUNCE_MS);
}

function persistDraft(session: ReviewComposerSession) {
	// Never write before the restore has landed: an empty autosave racing the
	// read would erase the draft it is about to restore.
	if (!session.restoreSettled) return;

	const path = repoPath;
	const { text } = session.draft;
	const { anchor } = captured;
	const aboutWholeFile = wholeFile;
	void session.writeAutosave(() =>
		saveDraft(path, text, anchor, aboutWholeFile),
	);
}

async function submit(action: SendAction) {
	if (submitDisabled) return;

	const close = onclose;
	const add = addition(action === "hold" || batchHeld ? "hold" : "send");
	if (await composerSession.draft.send(action, add)) close();
}

/** Adds the comment to what it is about now, wherever the view moves while it
 *  is on its way. */
function addition(delivery: Delivery): (text: string) => Promise<boolean> {
	const session = composerSession;
	const path = repoPath;
	const lines = currentFile;
	const { anchor, cachedExcerpt } = captured;
	const resolveCommit = resolveCommitOid;
	const reviewId = originatingReviewId;
	const about = { delivery, wholeFile };

	return async (text) => {
		await session.settleAutosave();
		if (reviewId !== activeReviewId) return false;
		if (lines) return addCurrentFileThread(path, { ...about, ...lines, text });

		const commit_oid = resolveCommit
			? await resolveCommit()
			: anchor.commit_oid;
		if (commit_oid === null || reviewId !== activeReviewId) return false;

		return addThread(path, {
			...about,
			text,
			anchor: { ...anchor, commit_oid },
			cachedExcerpt,
		});
	};
}

// Cancelling abandons the draft, so the row goes with it — otherwise the next
// composer reopens with text the user already chose to discard.
async function cancel() {
	const close = onclose;
	const path = repoPath;
	if (await composerSession.cancel(() => deleteDraft(path))) close();
}

function rangeHeading(start: number, end: number): string {
	return start === end
		? `Comment on line ${start}`
		: `Comments on lines ${start}-${end}`;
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
	bind:text={draft.text}
	busy={composerSession.busy}
	submitLabel={batchHeld ? "Add to batch" : "Add comment"}
	{submitDisabled}
	onsubmit={() => void submit("submit")}
	onhold={batchHeld ? undefined : () => void submit("hold")}
	oncancel={cancel}
	oninput={scheduleDraftSave}
>
	{#snippet heading()}
		<MessageSquare size={12} class="shrink-0 text-accent" aria-hidden="true" />
		{#if wholeFile}
			<span
				title="Lines {captured.anchor.start_line}-{captured.anchor.end_line}"
				>Comment on this file</span
			>
		{:else}
			{rangeHeading(captured.anchor.start_line, captured.anchor.end_line)}
		{/if}
	{/snippet}
</ComposerFrame>
