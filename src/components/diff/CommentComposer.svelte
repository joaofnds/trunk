<script lang="ts">
import MessageSquare from "@lucide/svelte/icons/message-square";
import { untrack } from "svelte";
import type { Delivery } from "../../lib/command-arguments.js";
import type { Review } from "../../lib/command-replies.js";
import { reportErrorToast } from "../../lib/error-report.js";
import { createOwnedTimer } from "../../lib/owned-timer.js";
import type { CommentDraft } from "../../lib/review/comment-draft.js";
import {
	draftOn,
	isDraftOn,
	mayLandIn,
} from "../../lib/review/composer-draft.js";
import type { ComposerPlacement } from "../../lib/review/composer-place.js";
import type {
	ReviewComposerCapture,
	ReviewComposerTarget,
} from "../../lib/review/composer-target.js";
import {
	addCurrentFileThread,
	addThread,
	commitToCommentOn,
	deleteDraft,
	getDraft,
	saveDraft,
} from "../../lib/review/review-comment-actions.js";
import type { ReviewComposerSession } from "../../lib/review/review-composer.svelte.js";
import Keycaps from "../../lib/ui/Keycaps.svelte";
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
	composerSession: ReviewComposerSession;
	activeReview: Pick<Review, "id" | "title" | "pending_count"> | null;
}

const {
	target,
	captured,
	repoPath,
	onclose,
	canSubmit,
	composerSession,
	activeReview,
	extendable,
	placement,
}: Props = $props();

const draft = $derived(composerSession.draft);
const submitting = $derived(composerSession.submitting);
const wholeFile = $derived(captured.wholeFile);
const activeReviewId = $derived(activeReview?.id ?? null);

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
		reportErrorToast(error, "Could not restore the draft");
	}
}

const DRAFT_DEBOUNCE_MS = 300;
const draftSave = createOwnedTimer();

const savable = $derived(canSubmit && draft.savable);

const written: CommentDraft = {
	get text() {
		return draft.text;
	},
	get busy() {
		return composerSession.busy;
	},
	get savable() {
		return savable;
	},
	write: (text) => {
		draft.write(text);
		scheduleDraftSave();
	},
};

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

async function submit(delivery: Delivery) {
	if (!savable || submitting) return;

	const close = onclose;
	const add = addition(delivery);
	if (await composerSession.draft.save(delivery, add)) close();
}

function addition(delivery: Delivery): (text: string) => Promise<boolean> {
	const session = composerSession;
	const path = repoPath;
	const sent = target;
	const { lines, cachedExcerpt } = captured;
	const reviewId = activeReviewId;
	const about = { delivery, wholeFile };

	return async (text) => {
		await session.settleAutosave();
		if (!mayLandIn(reviewId, activeReviewId)) return false;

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
		if (commit_oid === null) return false;

		if (!mayLandIn(reviewId, activeReviewId)) return false;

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
		: `Comment on lines ${start}–${end}`;
}

registerUpdateBlocker(() =>
	!composerSession.restoreSettled || submitting
		? "Wait for the comment draft to finish loading or saving."
		: null,
);
</script>

{#snippet extendHint()}
	<Keycaps keys={["⇧"]} />
	click a line number to extend ·{" "}
{/snippet}

<ComposerFrame
	{activeReview}
	placeholder="Leave a comment… Markdown supported"
	editorVariant={placement === "footer" ? "footer" : "flush"}
	hint={placement === "row" && extendable ? extendHint : undefined}
	draft={written}
	submitLabel="Add Comment"
	onsubmit={(delivery) => void submit(delivery)}
	oncancel={cancel}
	escapeKey="leaves"
>
	{#snippet heading()}
		<MessageSquare size={12} class="shrink-0 text-accent" aria-hidden="true" />
		{#if wholeFile}
			<span
				data-tooltip="Lines {captured.lines.start_line}-{captured.lines
					.end_line}"
				>Comment on this file</span
			>
		{:else}
			{rangeHeading(captured.lines.start_line, captured.lines.end_line)}
		{/if}
	{/snippet}
</ComposerFrame>
