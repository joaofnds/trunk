<script lang="ts">
import MessageSquare from "@lucide/svelte/icons/message-square";
import { untrack } from "svelte";
import { copyText } from "../../lib/clipboard.js";
import type { Delivery } from "../../lib/command-arguments.js";
import type { Review, ReviewId } from "../../lib/command-replies.js";
import type { SendAction } from "../../lib/draft-text.svelte.js";
import { reportErrorToast } from "../../lib/error-report.js";
import { createOwnedTimer } from "../../lib/owned-timer.js";
import type { ComposerPlacement } from "../../lib/review/composer-place.js";
import {
	addCurrentFileThread,
	addThread,
	commitToCommentOn,
	deleteDraft,
	getDraft,
	saveDraft,
} from "../../lib/review/review-comment-actions.js";
import {
	draftOn,
	isDraftOn,
	type ReviewComposerCapture,
	type ReviewComposerSession,
	type ReviewComposerTarget,
} from "../../lib/review/review-composer.svelte.js";
import { registerUpdateBlocker } from "../../lib/updates/updates-context.js";
import ComposerFrame from "../review/ComposerFrame.svelte";

interface Props {
	target: ReviewComposerTarget;
	captured: ReviewComposerCapture;
	repoPath: string;
	onclose: () => void;
	extendable: boolean;
	placement: ComposerPlacement;
	canSubmit: boolean;
	originatingReviewId: ReviewId | null;
	activeReviewId: ReviewId | null;
	composerSession: ReviewComposerSession;
	activeReview: Pick<Review, "id" | "title" | "pending_count"> | null;
}

let {
	target,
	captured,
	repoPath,
	onclose,
	canSubmit,
	originatingReviewId,
	activeReviewId,
	composerSession,
	activeReview,
	extendable,
	placement,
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
	const about = target;
	const lines = captured;
	try {
		await session.restoreDraft(async () => {
			const saved = await getDraft(path);
			return saved && isDraftOn(saved, about, lines) ? saved.text : null;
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
	const unsent = draftOn(target, captured, session.draft.text);
	void session.writeAutosave(() => saveDraft(path, unsent));
}

async function submit(action: SendAction) {
	if (submitDisabled) return;

	const close = onclose;
	const add = addition(action === "hold" || batchHeld ? "hold" : "send");
	if (await composerSession.draft.send(action, add)) close();
}

function addition(delivery: Delivery): (text: string) => Promise<boolean> {
	const session = composerSession;
	const path = repoPath;
	const sent = target;
	const { lines, cachedExcerpt } = captured;
	const reviewId = originatingReviewId;
	const about = { delivery, wholeFile };

	return async (text) => {
		await session.settleAutosave();
		if (reviewId !== activeReviewId) return false;
		if (sent.kind === "current_file") {
			return addCurrentFileThread(path, {
				...about,
				text,
				filePath: lines.file_path,
				startLine: lines.start_line,
				endLine: lines.end_line,
			});
		}

		const commit_oid = await commitToCommentOn(path, sent);
		if (commit_oid === null || reviewId !== activeReviewId) return false;

		return addThread(path, {
			...about,
			text,
			anchor: { commit_oid, ...lines },
			cachedExcerpt,
		});
	};
}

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
			<span title="Lines {captured.lines.start_line}-{captured.lines.end_line}"
				>Comment on this file</span
			>
		{:else}
			{rangeHeading(captured.lines.start_line, captured.lines.end_line)}
		{/if}
	{/snippet}
</ComposerFrame>
