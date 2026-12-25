<script lang="ts">
import { onDestroy, onMount, tick } from "svelte";
import { reportErrorToast } from "../../lib/error-report.js";
import { shortcutModifier } from "../../lib/keyboard.js";
import { machineConnections } from "../../lib/machines/machine-connections.svelte.js";
import { plural } from "../../lib/plural.js";
import {
	type CommitFormMode,
	CommitFormSession,
} from "../../lib/staging/commit-form-session.svelte.js";
import { CommitFormSubmission } from "../../lib/staging/commit-form-submission.js";
import { isStashing } from "../../lib/staging/stash-actions.js";
import Button from "../../lib/ui/Button.svelte";
import Tab from "../../lib/ui/Tab.svelte";
import TabStrip from "../../lib/ui/TabStrip.svelte";
import TextArea from "../../lib/ui/TextArea.svelte";
import TextField from "../../lib/ui/TextField.svelte";

const MODES: readonly { mode: CommitFormMode; label: string }[] = [
	{ mode: "commit", label: "Commit" },
	{ mode: "amend", label: "Amend" },
	{ mode: "stash", label: "Stash" },
];

interface Props {
	repoPath: string;
	stagedCount: number;
	showStagedCount: boolean;
	session: CommitFormSession;
	/** The Summary field took or lost the focus while it holds the commit draft. */
	ondraftsummaryfocuschange: (focused: boolean) => void;
}

let {
	repoPath,
	stagedCount,
	showStagedCount,
	session,
	ondraftsummaryfocuschange,
}: Props = $props();
const submission = new CommitFormSubmission({
	repository: () => repoPath,
	session: () => session,
	unconfirmed: machineConnections()?.unconfirmed,
});

let subjectError = $state("");
let subjectInput = $state<HTMLInputElement | null>(null);
let subjectFocused = $state(false);
const draftSummaryFocused = $derived(
	subjectFocused && session.mode !== "amend",
);
let reportedDraftSummaryFocus = false;

function setSubject(value: string) {
	subjectError = "";
	session.write({ subject: value });
}

const subjectLength = $derived(session.message.subject.length);
const counterVisible = $derived(subjectLength >= 60);
const subjectOverLimit = $derived(subjectLength > 72);

const buttonLabel = $derived.by(() => {
	if (showStagedCount && session.mode === "commit") {
		return `Commit ${plural(stagedCount, "staged file")}`;
	}

	return MODES.find(({ mode }) => mode === session.mode)?.label;
});

const anyStaged = $derived(stagedCount > 0);

/** Set by a submit, and gone once what it was about has changed. */
let stagedError = $derived.by(() => {
	void anyStaged;
	void session.mode;
	return "";
});

async function handleModeSwitch(newMode: CommitFormMode) {
	if (newMode === session.mode) return;

	session.mode = newMode;
	subjectError = "";
	await refreshAmend();
}

/** An amend the user has not edited shows HEAD as it is now, since the commit it
 *  was filled from may be gone. Edits are kept, and stay aimed at the commit they
 *  were written for. */
async function refreshAmend() {
	if (session.mode !== "amend" || session.amend.edited) return;

	try {
		await session.amend.aimAtHead(repoPath);
	} catch (e) {
		reportErrorToast(e, "Could not load the last commit's message");
	}
}

onMount(() => void refreshAmend());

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
	ondraftsummaryfocuschange(focused);
}

$effect(() => reportDraftSummaryFocus(draftSummaryFocused));

// Removing the focused field need not fire a blur, which would leave the
// WIP row drawing its pencil for a field that is gone.
onDestroy(() => reportDraftSummaryFocus(false));

async function handleSubmit() {
	if (session.committing) return;

	subjectError = missingSubject();
	stagedError = subjectError ? "" : missingChanges();
	if (subjectError || stagedError) return;

	await submission.send();
}

function missingSubject(): string {
	const optional = session.mode === "stash";
	return optional || session.message.subject.trim()
		? ""
		: "Subject is required";
}

// Stash repeats the backend's nothing_to_stash wording, so the user reads the
// same next step wherever they stash from.
function missingChanges(): string {
	if (session.mode === "amend" || anyStaged) return "";

	return session.mode === "stash"
		? "Nothing to stash. Stage changes first."
		: "No files staged";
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
			>{subjectLength}/72</span
		>
	{/if}
{/snippet}

<div class="flex flex-col shrink-0 gap-2 p-2">
	<TabStrip aria-label="Commit mode">
		{#each MODES as { mode, label }}
			<Tab
				selected={session.mode === mode}
				disabled={session.committing}
				onclick={() => handleModeSwitch(mode)}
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
			bind:value={() => session.message.subject, setSubject}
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
					bind:value={
						() => session.message.body,
						(body) => session.write({ body })
					}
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
