<script lang="ts">
import { onDestroy, onMount, tick } from "svelte";
import {
	type CommitFormMode,
	CommitFormSession,
} from "../lib/commit-form-session.svelte.js";
import { reportErrorToast } from "../lib/error-report.js";
import { isTrunkError, safeInvoke, type TrunkError } from "../lib/invoke.js";
import { shortcutModifier } from "../lib/keyboard.js";
import {
	AMEND,
	COMMIT,
	machineConnections,
	reportWriteFailure,
} from "../lib/machine-connections.svelte.js";
import { isStashing, saveStash } from "../lib/stash-actions.js";
import { clearErrorToasts } from "../lib/toast.svelte.js";
import type { HeadCommitMessage } from "../lib/types.js";
import Button from "../lib/ui/Button.svelte";
import Tab from "../lib/ui/Tab.svelte";
import TabStrip from "../lib/ui/TabStrip.svelte";
import TextArea from "../lib/ui/TextArea.svelte";
import TextField from "../lib/ui/TextField.svelte";

interface Props {
	repoPath: string;
	stagedCount: number;
	showStagedCount?: boolean;
	session?: CommitFormSession;
	/** The Summary field took or lost the focus while it holds the commit draft. */
	ondraftsummaryfocuschange?: (focused: boolean) => void;
}

let {
	repoPath,
	stagedCount,
	showStagedCount = false,
	session = new CommitFormSession(),
	ondraftsummaryfocuschange,
}: Props = $props();
const connections = machineConnections();

let subjectError = $state("");
let stagedError = $state("");
let subjectInput = $state<HTMLInputElement | null>(null);
let subjectFocused = $state(false);
// Commit and Stash both edit the draft, as getSubject says; Amend edits HEAD's message.
const draftSummaryFocused = $derived(
	subjectFocused && session.mode !== "amend",
);
let reportedDraftSummaryFocus = false;

function getSubject() {
	return session.mode === "amend" ? session.amendSubject : session.draftSubject;
}

function setSubject(value: string) {
	if (subjectError) subjectError = "";
	if (session.mode === "amend") {
		session.amendSubject = value;
	} else {
		session.draftSubject = value;
	}
}

function getBody() {
	return session.mode === "amend" ? session.amendBody : session.draftBody;
}

function setBody(value: string) {
	if (session.mode === "amend") {
		session.amendBody = value;
	} else {
		session.draftBody = value;
	}
}

function clearCommittedSubject(subject: string) {
	if (session.draftSubject === subject) session.draftSubject = "";
}

function clearCommittedBody(body: string) {
	if (session.draftBody === body) session.draftBody = "";
}

let counterVisible = $derived(getSubject().length >= 60);
let subjectOverLimit = $derived(getSubject().length > 72);

let buttonLabel = $derived.by(() => {
	if (showStagedCount && session.mode === "commit") {
		return `Commit ${stagedCount} staged ${stagedCount === 1 ? "file" : "files"}`;
	}
	return session.mode === "commit"
		? "Commit"
		: session.mode === "amend"
			? "Amend"
			: "Stash";
});

// Clear stagedError when stagedCount changes or mode changes
$effect(() => {
	void stagedCount;
	void session.mode;
	stagedError = "";
});

async function handleModeSwitch(newMode: CommitFormMode) {
	if (newMode === session.mode) return;
	session.mode = newMode;
	subjectError = "";

	// An amend buffer the user has not edited shows HEAD as it is now, since the
	// commit it was filled from may be gone. Edits are kept, and stay aimed at the
	// commit they were written for. The draft is never read or written here.
	if (newMode === "amend" && amendUntouched()) {
		try {
			await seedAmend();
		} catch (e) {
			console.error("Failed to get HEAD commit message:", e);
		}
	}
}

/** Puts the caret at the end of the commit draft's Summary, returning the form
 *  to Commit first, since the draft is what the uncommitted-changes row shows.
 *  A submit in flight keeps its mode, and its success returns the form to Commit. */
export async function focusDraftSummary() {
	if (!session.committing) await handleModeSwitch("commit");
	await tick();
	if (!subjectInput) return;

	const end = subjectInput.value.length;
	subjectInput.focus();
	subjectInput.setSelectionRange(end, end);
}

function reportDraftSummaryFocus(focused: boolean) {
	if (focused === reportedDraftSummaryFocus) return;
	reportedDraftSummaryFocus = focused;
	ondraftsummaryfocuschange?.(focused);
}

$effect(() => reportDraftSummaryFocus(draftSummaryFocused));

// Removing the focused field need not fire a blur, which would leave the
// WIP row drawing its pencil for a field that is gone.
onDestroy(() => reportDraftSummaryFocus(false));

// An amend left untouched while the form was closed shows HEAD as it is now.
onMount(() => {
	if (session.mode !== "amend" || !amendUntouched()) return;

	seedAmend().catch((e) =>
		console.error("Failed to get HEAD commit message:", e),
	);
});

function amendUntouched() {
	return (
		session.amendSubject === session.amendSeed.subject &&
		session.amendBody === session.amendSeed.body
	);
}

// Aim the amend at HEAD, and show HEAD's message unless the user has edited the
// buffer, during this read included. Answers HEAD, or null when a later read or
// leaving Amend made this one moot.
async function seedAmend(): Promise<HeadCommitMessage | null> {
	const seeding = ++session.amendSeeding;
	const head = await safeInvoke<HeadCommitMessage>("get_head_commit_message", {
		path: repoPath,
	});
	if (seeding !== session.amendSeeding || session.mode !== "amend") return null;
	session.amendHeadOid = head.oid;
	if (amendUntouched()) {
		session.amendSubject = head.subject;
		session.amendBody = head.body ?? "";
		session.amendSeed = {
			subject: session.amendSubject,
			body: session.amendBody,
		};
	}
	return head;
}

async function handleSubmit() {
	if (session.committing) return;

	subjectError = "";
	stagedError = "";

	const subject = getSubject();
	const body = getBody();

	// Stash mode: subject is optional (stash name). Commit/amend: subject required.
	if (session.mode !== "stash" && !subject.trim()) {
		subjectError = "Subject is required";
		return;
	}

	// All modes require staged files (except amend which can amend message-only).
	// Stash mode repeats the backend's nothing_to_stash wording, so the guard and
	// stash_save name the same next step wherever the user reaches stashing from.
	if (session.mode !== "amend" && stagedCount === 0) {
		stagedError =
			session.mode === "stash"
				? "Nothing to stash. Stage changes first."
				: "No files staged";
		return;
	}

	session.committing = true;
	try {
		if (session.mode === "amend") {
			// An unedited buffer leaves the message to git, which keeps it byte for
			// byte, where the subject and body it was shown as would rewrap it.
			const message = amendUntouched()
				? null
				: { subject: subject.trim(), body: body.trim() || null };
			const expectedHeadOid = await amendTarget();
			if (expectedHeadOid === null) return;
			await safeInvoke("amend_commit", {
				path: repoPath,
				message,
				expectedHeadOid,
			});
			// Amend never touches the WIP draft: clear only the amend buffer so the
			// next amend re-fetches fresh HEAD, and leave the draft (and its parent
			// callbacks) alone.
			session.amendSubject = "";
			session.amendBody = "";
			session.amendSeed = { subject: "", body: "" };
			session.amendHeadOid = null;
		} else if (session.mode === "stash") {
			if (!(await saveStash(repoPath, subject.trim()))) return;
			clearCommittedSubject(subject);
		} else {
			await safeInvoke("create_commit", {
				path: repoPath,
				subject: subject.trim(),
				body: body.trim() || null,
			});
			clearCommittedSubject(subject);
			clearCommittedBody(body);
		}
		clearErrorToasts();
		session.mode = "commit"; // Always reset to commit mode after any successful operation
	} catch (e) {
		if (isTrunkError(e) && e.code === "amend_stale") {
			await retargetAmend(e);
		} else {
			const amending = session.mode === "amend";
			reportWriteFailure(
				connections,
				repoPath,
				amending ? AMEND : COMMIT,
				e,
				amending ? "Amend failed" : "Commit failed",
			);
		}
	} finally {
		session.committing = false;
	}
}

// A buffer whose HEAD read failed names no commit, and its amend goes to HEAD.
// Null when HEAD cannot be read now either, which it toasts: no amend was sent,
// so nothing says over the repository that one may have been made.
async function amendTarget(): Promise<string | null> {
	if (session.amendHeadOid !== null) return session.amendHeadOid;
	try {
		const head = await safeInvoke<HeadCommitMessage>(
			"get_head_commit_message",
			{ path: repoPath },
		);
		return head.oid;
	} catch (e) {
		reportErrorToast(e, "Amend failed");
		return null;
	}
}

// HEAD is not the commit the amend was aimed at. The next Amend goes to the commit
// HEAD is now, and the toast names it, so it replaces only a commit the user was
// told about: under its own message when the buffer was not edited, or under the
// edits when it was.
async function retargetAmend(refusal: TrunkError) {
	const edited = !amendUntouched();
	let head: HeadCommitMessage | null = null;
	try {
		head = await seedAmend();
	} catch {}
	const next =
		head === null
			? ""
			: `. HEAD is now "${head.subject}". ${edited ? "Amend again to amend it with this message." : "The form now shows its message."}`;
	reportErrorToast(
		{ ...refusal, message: refusal.message + next },
		"Amend failed",
	);
}

// A held key or the second click of a double click repeats a submit the user
// already made, and after a refused amend it would amend the commit the toast
// has only just named.
function submitOnModEnter(e: KeyboardEvent) {
	if (e.key !== "Enter" || !shortcutModifier(e) || e.isComposing) return;

	e.preventDefault();
	if (e.repeat) return;

	void handleSubmit();
}

function submitOnClick(e: MouseEvent) {
	if (e.detail > 1) return;

	void handleSubmit();
}
</script>

{#snippet subjectCounter()}
	{#if counterVisible}
		<span
			data-testid="subject-counter"
			data-over={subjectOverLimit}
			class="pointer-events-none font-mono text-caption"
			style:color={subjectOverLimit
				? "var(--color-danger)"
				: "var(--color-text-subtle)"}
			>{getSubject().length}/72</span
		>
	{/if}
{/snippet}

<div class="flex flex-col shrink-0 gap-2 p-2">
	<TabStrip aria-label="Commit mode">
		{#each [
			["commit", "Commit"],
			["amend", "Amend"],
			["stash", "Stash"],
		] as [tab, label]}
			<Tab
				selected={session.mode === tab}
				disabled={session.committing}
				onclick={() => handleModeSwitch(tab as CommitFormMode)}
			>
				{label}
			</Tab>
		{/each}
	</TabStrip>

	<div class="flex flex-col gap-2">
		<TextField
			data-testid="commit-form-subject"
			size="lg"
			prose
			bind:ref={subjectInput}
			bind:value={getSubject, setSubject}
			onfocus={() => (subjectFocused = true)}
			onblur={() => (subjectFocused = false)}
			onkeydown={submitOnModEnter}
			placeholder={session.mode === "stash"
				? "Stash name (optional)"
				: "Summary (required)"}
			trailing={subjectCounter}
		/>
		<div
			class="message-body grid overflow-hidden"
			class:resize-y={session.mode !== "stash"}
		>
			<div>
				{#if subjectError || stagedError}
					<p class="text-danger text-small leading-normal pb-1">
						{subjectError || stagedError}
					</p>
				{:else if session.mode === "stash"}
					<p class="text-text-muted text-small px-1">
						Only staged changes will be stashed.
					</p>
				{/if}
			</div>
			{#if session.mode !== "stash"}
				<TextArea
					fill
					bind:value={getBody, setBody}
					onkeydown={submitOnModEnter}
					placeholder="Description (optional)"
				/>
			{/if}
		</div>

		<div class="grid">
			<Button
				size="lg"
				variant="primary"
				data-testid="commit-form-submit"
				onclick={submitOnClick}
				busy={session.committing ||
					(session.mode === "stash" && isStashing(repoPath))}
			>
				{buttonLabel}
			</Button>
		</div>
	</div>
</div>

<style>
.message-body {
	--message-height: calc(3 * var(--leading-prose) + 2 * var(--u));
	height: var(--message-height);
	min-height: var(--message-height);
	grid-template-rows: auto minmax(0, 1fr);
}
</style>
