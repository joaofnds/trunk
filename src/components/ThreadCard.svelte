<script lang="ts">
// The orphan badge, the file-ref jump affordance, and the diff excerpt are
// panel-context decorations. An inline card sits under the code it is on, so
// it names its lines and its review in place of the file and the excerpt.

import ArrowUp from "@lucide/svelte/icons/arrow-up";
import Check from "@lucide/svelte/icons/check";
import FileText from "@lucide/svelte/icons/file-text";
import GitCommitHorizontal from "@lucide/svelte/icons/git-commit-horizontal";
import Pencil from "@lucide/svelte/icons/pencil";
import Trash2 from "@lucide/svelte/icons/trash-2";
import { flushSync, type Snippet, tick } from "svelte";
import { type CodeText, codeText } from "../lib/code-copy.js";
import { rangeOn } from "../lib/comment-matching.js";
import { ask } from "../lib/dialog.js";
import { externalLinks } from "../lib/external-links.js";
import { gapLength } from "../lib/full-file-anchor.js";
import { markup } from "../lib/markup.js";
import { currentMinute } from "../lib/now.svelte.js";
import { compactLabel } from "../lib/relative-time.js";
import {
	addReply,
	deleteReply,
	editReply,
	setThreadState,
} from "../lib/review-comment-actions.js";
import {
	linkCommitReferences,
	reviewCommitLinks,
} from "../lib/review-commit-links.svelte.js";
import {
	type CommentAction,
	createThreadEditorSession,
	type ThreadEditorSession,
} from "../lib/review-editors.svelte.js";
import { isSettled } from "../lib/review-filter.js";
import { REVIEW_KEYS } from "../lib/review-shortcuts.js";
import { reviewVisibility } from "../lib/review-visibility.svelte.js";
import { singleClick } from "../lib/single-click.js";
import { ThreadFolds } from "../lib/thread-folds.svelte.js";
import { CHANGE_TEXT } from "../lib/thread-timeline.js";
import type {
	Delivery,
	MergedSpan,
	Side,
	Thread,
	ThreadState,
} from "../lib/types.js";
import Button, { type ButtonVariant } from "../lib/ui/Button.svelte";
import LinkButton from "../lib/ui/LinkButton.svelte";
import RowAction from "../lib/ui/RowAction.svelte";
import CommentEditor from "./review/CommentEditor.svelte";
import FoldBar from "./review/FoldBar.svelte";
import StatePill from "./review/StatePill.svelte";
import ThreadMessage from "./review/ThreadMessage.svelte";
import UnreadMark from "./review/UnreadMark.svelte";
import ThreadReplies from "./ThreadReplies.svelte";

interface Props {
	thread: Thread;
	repoPath: string;
	onedit: (id: string, text: string) => Promise<boolean>;
	ondelete: (id: string) => void;
	// When true (default) confirm before deleting (mirrors the panel); when false
	// delete immediately (inline hosts).
	confirmDelete?: boolean;
	// "panel" (default) for the center-pane review panel; "inline" for diff /
	// commit-detail hosts, the compact card with no excerpt.
	variant?: "panel" | "inline";
	virtualized?: boolean;
	rangeLabel?: string;
	split?: boolean;
	rangeSwitcher?: Snippet;
	onjumpstart?: () => void;
	onpreviewrange?: (preview: boolean) => void;
	// Optional panel-only header decorations. Inline hosts omit these.
	onjump?: (thread: Thread) => void;
	jumpable?: boolean;
	orphaned?: boolean;
	orphanLabel?: string | null;
	// Under its file's header in the panel, the card names only the lines it
	// covers, since the header already names the file.
	scoped?: boolean;
	// The thread the panel keys act on. A pointer press or focus on one of its
	// controls makes this card the current thread.
	focused?: boolean;
	// Whether the focused card draws the cursor, which only the keys need.
	cursorShown?: boolean;
	onfocusrequest?: () => void;
	editorSession?: ThreadEditorSession;
	editorSessionForThread?: (thread: Thread) => ThreadEditorSession;
	// The panel marks a thread whose agent answer the user has not been shown.
	unread?: boolean;
	folds?: ThreadFolds;
	searchQuery?: string;
}

let {
	thread,
	repoPath,
	onedit,
	ondelete,
	confirmDelete = true,
	variant = "panel",
	virtualized = false,
	rangeLabel,
	split = false,
	rangeSwitcher,
	onjumpstart,
	onpreviewrange,
	onjump,
	jumpable = false,
	orphaned = false,
	orphanLabel = null,
	scoped = false,
	focused = false,
	cursorShown = false,
	onfocusrequest,
	editorSession,
	editorSessionForThread,
	unread = false,
	folds = new ThreadFolds(),
	searchQuery = "",
}: Props = $props();

// Only the panel shows a thread's replies to the user, so only its cards are
// watched. A folded card draws no replies, so it counts as out of view.
const panelVisibility = reviewVisibility();
const commitLinks = reviewCommitLinks();
const visibility = $derived(variant === "panel" ? panelVisibility : undefined);

const fallbackEditorSession = createThreadEditorSession();
const editor = $derived(
	editorSessionForThread?.(thread) ?? editorSession ?? fallbackEditorSession,
);
let collapsed = $derived(searchQuery ? false : folds.isCollapsed(thread));

function toggleFold() {
	if (searchQuery) collapsed = !collapsed;
	else folds.toggle(thread);
}
const peek = $derived(
	thread.text
		.replace(/```[\s\S]*?```/g, "")
		.replace(/[`*]/g, "")
		.replace(/\s+/g, " ")
		.trim(),
);
// The header names the thread's latest move, so a collapsed card still says
// whether the agent claimed it.
const lastChange = $derived(thread.history?.at(-1) ?? null);
const draft = $derived(editor.rootEdit);
const replyDraft = $derived(editor.reply);
const rootEditSaving = $derived(editor.rootEditSaving);
const replySaving = $derived(editor.replySaving);
const replyBusy = $derived(editor.replyBusy);
let rootEditor: ReturnType<typeof CommentEditor> | undefined = $state();

let replyEditor: ReturnType<typeof CommentEditor> | undefined = $state();

export function focusReply() {
	// Mount the card's editors before focusing the one this gesture requested.
	if (collapsed) flushSync(toggleFold);
	replyEditor?.focusForWriting();
}

// Where the comment points, whichever shape it holds. A current-file thread
// carries no anchor, so without this it rendered a card with no location at all
// and the user could not tell what it was about. The line shown is the one the
// backend last resolved the block to, falling back to the range at pin time
// before any recompute has run.
const location = $derived.by(() => {
	if (thread.anchor !== null) {
		return {
			path: thread.anchor.file_path,
			start: thread.anchor.start_line,
			end: thread.anchor.end_line,
		};
	}
	const pin = thread.content_pin;
	if (!pin) return null;

	const start = thread.resolved_start_line ?? pin.start_line;
	return {
		path: pin.file_path,
		start,
		end: start + (pin.end_line - pin.start_line),
	};
});

const wholeFile = $derived(thread.whole_file);

const scopeLabel = $derived(
	location === null
		? ""
		: wholeFile
			? "Whole file"
			: location.start === location.end
				? `Line ${location.start}`
				: `Lines ${location.start}–${location.end}`,
);

const inlineLocation = $derived.by(() => {
	if (!location) return "";
	if (wholeFile) return "Whole file";
	if (location.start === location.end) return `L${location.start}`;

	const side = !split
		? ""
		: rangeOn(thread, "Old")
			? "before "
			: rangeOn(thread, "New")
				? "after "
				: "";
	return `Comment on ${side}lines ${location.start}–${location.end}`;
});

const locationRange = $derived(
	location === null || wholeFile ? "" : `:L${location.start}-L${location.end}`,
);

const locationTitle = $derived(
	location === null
		? ""
		: wholeFile
			? location.path
			: `${location.path}:L${location.start}-L${location.end}`,
);

const orphanReason = $derived(
	orphanLabel ? orphanLabel[0].toUpperCase() + orphanLabel.slice(1) : null,
);

// A current-file excerpt is plain code, like the full-file source: it is the
// file's own lines, with no diff prefixes to strip.
const excerptSource = $derived(thread.anchor?.source ?? "FullFile");

// The directory recedes so the file name and the range carry the location.
const locationDir = $derived(
	location === null
		? ""
		: location.path.slice(0, location.path.lastIndexOf("/") + 1),
);
const locationName = $derived(
	location === null ? "" : location.path.slice(locationDir.length),
);

// Parse the comment's cached_excerpt into rendered lines. Diff-source excerpts
// carry +/-/space prefixes per `prefixLine` in diff-anchor.ts; full-file ones
// are plain code with no prefix, broken by a marker where lines were skipped.
// Splitting the gutter out (vs. inlining the `+/-` into the content span) keeps
// copy-paste clean.
interface ParsedLine {
	kind: "add" | "del" | "context" | "plain" | "gap";
	gutter: string;
	content: string;
	skipped: number;
	spans: readonly MergedSpan[];
}
interface ExcerptLine extends ParsedLine {
	number: number | null;
}
function parseExcerpt(
	text: string,
	source: "Diff" | "FullFile",
	spans: readonly (readonly MergedSpan[])[],
): ParsedLine[] {
	return parseLines(text, source).map((line, i) => ({
		...line,
		spans: spans[i] ?? [],
	}));
}
function parseLines(
	text: string,
	source: "Diff" | "FullFile",
): Omit<ParsedLine, "spans">[] {
	const lines = text.split("\n");
	if (source === "FullFile") {
		return lines.map((content) => {
			const skipped = gapLength(content);
			return skipped === null
				? { kind: "plain", gutter: " ", content, skipped: 0 }
				: { kind: "gap", gutter: " ", content, skipped };
		});
	}
	return lines.map((line) => {
		if (line.startsWith("+")) {
			return { kind: "add", gutter: "+", content: line.slice(1), skipped: 0 };
		}
		if (line.startsWith("-")) {
			return { kind: "del", gutter: "-", content: line.slice(1), skipped: 0 };
		}
		if (line.startsWith(" ")) {
			return {
				kind: "context",
				gutter: " ",
				content: line.slice(1),
				skipped: 0,
			};
		}
		// Defensive fallback (e.g. blank line in the source slice).
		return { kind: "plain", gutter: " ", content: line, skipped: 0 };
	});
}

// The range bounds the selected lines, while a diff excerpt also holds the
// unselected lines between them. So the excerpt's first numbered line is known
// only when an end of the excerpt is a numbered line, or when the numbered
// lines fill the range exactly. Otherwise no number is shown rather than a
// wrong one.
function firstNumber(
	lines: ParsedLine[],
	otherSide: ParsedLine["kind"],
	range: { start: number; end: number },
): number | null {
	const numbered = lines.filter(
		(line) => line.kind !== otherSide && line.kind !== "gap",
	).length;
	if (lines[0]?.kind !== otherSide) return range.start;
	if (lines[lines.length - 1].kind !== otherSide) {
		return range.end - numbered + 1;
	}
	if (numbered === range.end - range.start + 1) return range.start;
	return null;
}

// The anchored side's line numbers. A line only the other side holds has no
// number on this one, and a gap marker advances past the lines it stands for.
function numberLines(
	lines: ParsedLine[],
	side: Side,
	range: { start: number; end: number },
): ExcerptLine[] {
	const otherSide = side === "New" ? "del" : "add";
	let next = firstNumber(lines, otherSide, range);
	return lines.map((line) => {
		if (next === null || line.kind === otherSide) {
			return { ...line, number: null };
		}
		if (line.kind === "gap") {
			next += line.skipped;
			return { ...line, number: null };
		}
		const number = next;
		next += 1;
		return { ...line, number };
	});
}

// The excerpt is shown from its least indented line, so a block deep in a
// function keeps its shape without spending the card's width on indentation.
function dedent(lines: ExcerptLine[]): ExcerptLine[] {
	const indents = lines
		.filter((line) => line.kind !== "gap" && line.content.trim() !== "")
		.map((line) => line.content.length - line.content.trimStart().length);
	const indent = indents.length === 0 ? 0 : Math.min(...indents);
	return lines.map((line) =>
		line.kind === "gap"
			? line
			: {
					...line,
					content: line.content.slice(indent),
					spans: shiftSpans(line.spans, indent),
				},
	);
}

// A span's offsets count from the line's code, so the indent the dedent drops
// moves every span back by it, and a span wholly inside the indent goes.
function shiftSpans(
	spans: readonly MergedSpan[],
	by: number,
): readonly MergedSpan[] {
	return spans
		.map((span) => ({
			...span,
			start: Math.max(0, span.start - by),
			end: span.end - by,
		}))
		.filter((span) => span.end > span.start);
}

const excerptLines = $derived(
	location === null || !thread.cached_excerpt
		? []
		: dedent(
				numberLines(
					parseExcerpt(
						thread.cached_excerpt,
						excerptSource,
						thread.excerpt_spans ?? [],
					),
					thread.anchor?.side ?? "New",
					location,
				),
			),
);

const EXCERPT_CAP = 10;
let excerptOpen = $state(false);
const excerptCut = $derived(rowsHolding(excerptLines, EXCERPT_CAP));
const linesPastCap = $derived(
	excerptLines.slice(excerptCut).filter((line) => line.kind !== "gap").length,
);
const excerptShown = $derived(
	excerptOpen ? excerptLines : excerptLines.slice(0, excerptCut),
);

const excerptCode: CodeText = (row) => {
	const line = excerptShown[row];
	if (line?.kind === "gap") return;

	return line?.content;
};

// An unchanged-lines marker is a row but stands for no line of the selection,
// so the cap counts lines of code.
function rowsHolding(lines: readonly ExcerptLine[], count: number): number {
	let seen = 0;
	for (const [at, line] of lines.entries()) {
		if (line.kind !== "gap") seen += 1;
		if (seen === count) return at + 1;
	}
	return lines.length;
}

async function toggleExcerpt(control: HTMLElement) {
	excerptOpen = !excerptOpen;
	if (excerptOpen) return;
	// Folding drops the lines above the reader, so the control comes back into
	// view to keep them on this card.
	await tick();
	control.scrollIntoView({ block: "nearest" });
}

async function openEdit() {
	draft.open(thread.text);
	if (virtualized) {
		await tick();
		rootEditor?.focus();
	}
}

function cancelEdit() {
	draft.close();
}

async function saveEdit() {
	const submittedEditor = editor;
	const submittedDraft = draft;
	if (!submittedDraft.valid) return;

	const text = submittedDraft.text;
	const submittedRevision = submittedDraft.revision;
	submittedEditor.setRootEditSaving(true);
	try {
		const saved = await onedit(thread.id, text);
		if (saved && submittedDraft.revision === submittedRevision) {
			submittedDraft.close();
		}
	} finally {
		submittedEditor.setRootEditSaving(false);
	}
}

async function submitReply(delivery: Delivery, action: CommentAction) {
	const submittedEditor = editor;
	const submittedDraft = replyDraft;
	if (!submittedDraft.valid || replySaving) return;

	const text = submittedDraft.text;
	const submittedRevision = submittedDraft.revision;
	submittedEditor.setReplyBusy(action);
	// addReply reports its own refusal (review-comment-actions.ts) rather than
	// rethrowing, but this still awaits it before clearing the draft so a
	// refused reply keeps the typed text on screen until the write settles.
	try {
		const saved = await addReply(repoPath, thread.id, text, delivery);
		if (saved && submittedDraft.revision === submittedRevision) {
			submittedDraft.close();
		}
	} finally {
		submittedEditor.setReplyBusy(null);
	}
}

// The card owns only the wording per target state; which targets to offer, and
// in what order, is `thread.allowed_transitions` — the backend's one transition
// matrix (spec §2), precomputed for the human channel. Total over the
// ThreadState union, so a member the human wire never sends today
// ("addressed") still renders instead of crashing.
const TRANSITION_LABELS: Record<ThreadState, string> = {
	done: "Mark done",
	dismissed: "Dismiss",
	open: "Reopen",
	addressed: "Mark addressed",
};

// Done is the step the thread is waiting for, so it takes the success tone.
const TRANSITION_VARIANTS: Record<ThreadState, ButtonVariant> = {
	done: "success",
	dismissed: "secondary",
	open: "secondary",
	addressed: "secondary",
};

// Dismiss comes first and Mark done last, so the step that closes the thread
// sits at the card's edge, whatever order the wire sends.
const TRANSITION_ORDER: ThreadState[] = [
	"dismissed",
	"addressed",
	"open",
	"done",
];

// A thread still waiting on the human offers only the two ways to settle it.
// Reopen beside Mark done on an addressed thread read as a contradiction, so
// rejecting the agent's claim is left to the panel's O key.
const unsettled = $derived(!isSettled(thread.state));

function shortcutHint(label: string, shortcut: string | undefined) {
	if (variant !== "panel" || shortcut === undefined) return undefined;
	const key = shortcut.toUpperCase();
	return {
		title: focused
			? `${label} (${key})`
			: `${label} (select this thread to use ${key})`,
		"aria-keyshortcuts": focused ? key : undefined,
	};
}

const stateActions = $derived(
	TRANSITION_ORDER.filter(
		(next) =>
			thread.allowed_transitions.includes(next) &&
			!(unsettled && next === "open"),
	).map((next) => ({
		label: TRANSITION_LABELS[next],
		variant: TRANSITION_VARIANTS[next],
		hint: shortcutHint(
			TRANSITION_LABELS[next],
			next === "addressed" ? undefined : REVIEW_KEYS[next],
		),
		next,
	})),
);

async function confirmedDeletion(
	prompt: string,
	title: string,
): Promise<boolean> {
	if (!confirmDelete) return true;
	return ask(prompt, { title, kind: "warning", okLabel: "Delete" });
}

let confirmingDelete = $state(false);

function requestDelete() {
	if (confirmDelete) {
		confirmingDelete = true;
		return;
	}
	ondelete(thread.id);
}

async function requestDeleteReply(replyId: string) {
	const confirmed = await confirmedDeletion(
		"Delete this reply? This cannot be undone.",
		"Delete reply",
	);
	if (!confirmed) return;
	deleteReply(repoPath, replyId);
}
</script>

<article
	class="comment-card comment-card-{variant}"
	data-thread-id={thread.id}
	tabindex="-1"
	aria-label={rangeLabel}
	aria-current={focused ? "true" : undefined}
	class:comment-card-attached={rangeLabel !== undefined}
	class:comment-card-cursor={focused && cursorShown}
	onpointerdown={onfocusrequest}
	onfocusin={(event) => {
		if (event.target !== event.currentTarget) onfocusrequest?.();
	}}
	class:comment-card-resolved={isSettled(thread.state)}
	class:comment-card-dismissed={thread.state === "dismissed"}
	class:comment-card-open={!collapsed}
	{@attach collapsed ? undefined : visibility?.cards.watch(thread.id)}
>
	<header
		class="comment-card-header"
		data-thread-heading={rangeLabel !== undefined ? "" : undefined}
	>
		<FoldBar
			noun="thread"
			inset={rangeLabel ? "range" : "thread"}
			{collapsed}
			ontoggle={toggleFold}
		>
			{@render headerContent()}
		</FoldBar>
	</header>

	{#if !collapsed}
		{#if variant === "panel" && excerptLines.length > 0}
			<div
				class="comment-card-diff"
				data-code-selection
				{@attach codeText(excerptCode)}
				class:comment-card-diff-dim={thread.stale || orphaned}
			>
				<div class="py-1">
					{#each excerptShown as line, i (i)}
						<div class="diff-line diff-line-{line.kind}">
							<span class="diff-number select-none">{line.number ?? ""}</span>
							<span class="diff-gutter select-none">{line.gutter}</span>
							<span class="diff-content select-text" data-code-line data-row={i}
								><span class="diff-code"
									>{#if line.spans.length > 0}
										{#each line.spans as span, j (j)}
											<span class={span.syntax_class}
												>{line.content.slice(span.start, span.end)}</span
											>
										{/each}
									{:else}
										{line.content}
									{/if}</span
								><span class="line-end" aria-hidden="true">{"\t"}</span></span
							>
						</div>
					{/each}
				</div>
				{#if linesPastCap > 0}
					<p class="m-0 flex h-control items-center px-3 font-sans text-small">
						<LinkButton
							tone="accent"
							onclick={(event) => toggleExcerpt(event.currentTarget)}
							>{excerptOpen
								? "Show fewer lines"
								: `Show ${linesPastCap} more ${linesPastCap === 1 ? "line" : "lines"}`}</LinkButton
						>
					</p>
				{/if}
			</div>
		{/if}

		<!-- Comment text stays strong even when orphaned (D-08), and dims only once
	     the thread is dismissed. -->
		<ThreadMessage
			channel={thread.channel}
			createdAt={thread.created_at}
			pending={thread.pending}
		>
			{#snippet actions()}
				{#if !draft.editing}
					<RowAction
						size="compact"
						aria-label="Edit comment"
						onclick={openEdit}
					>
						<Pencil size={12} aria-hidden="true" />
					</RowAction>
					<RowAction
						size="compact"
						tone="destructive"
						aria-label="Delete comment"
						onclick={requestDelete}
					>
						<Trash2 size={12} aria-hidden="true" />
					</RowAction>
				{/if}
			{/snippet}
			{#if draft.editing}
				<CommentEditor
					bind:this={rootEditor}
					bind:text={draft.text}
					focusOnMount={!virtualized}
					label="Edit comment"
					placeholder="Leave a comment"
					submitLabel="Save"
					submitDisabled={!draft.valid || rootEditSaving}
					busy={rootEditSaving ? "submit" : null}
					onsubmit={saveEdit}
					oncancel={cancelEdit}
					onescape={cancelEdit}
				/>
			{:else if thread.text_html !== undefined}
				<div
					class="comment-card-text markdown-body select-text"
					data-thread-root-body
					use:externalLinks
					{@attach linkCommitReferences(commitLinks, markup(thread.text_html))}
					>{@html markup(thread.text_html)}</div
				>
			{:else}
				{#key thread.text}
					<span
						class="comment-card-text select-text"
						data-thread-root-body
						data-prose-selection
						{@attach linkCommitReferences(commitLinks, thread.text)}
						>{thread.text}</span
					>
				{/key}
			{/if}
		</ThreadMessage>

		<ThreadReplies
			{searchQuery}
			replies={thread.replies}
			history={thread.history}
			follows={thread.follows}
			editorSession={editor}
			onreplyedit={(id, text) => editReply(repoPath, id, text)}
			onreplydelete={requestDeleteReply}
			dismissed={thread.state === "dismissed"}
			{virtualized}
			{visibility}
		>
			{#snippet composer()}
				<div
					class="thread-reply-composer flex flex-wrap items-center gap-2 px-1 py-2"
					data-thread-composer
				>
					<CommentEditor
						bind:this={replyEditor}
						bind:text={replyDraft.text}
						label="Reply"
						fieldHint={shortcutHint("Write a reply", REVIEW_KEYS.reply)}
						placeholder="Reply…"
						submitLabel={thread.batch_held ? "Add to batch" : "Reply"}
						submitDisabled={!replyDraft.valid || replySaving}
						busy={replyBusy}
						onsubmit={() =>
							void submitReply(thread.batch_held ? "hold" : "send", "submit")}
						onhold={thread.batch_held
							? undefined
							: () => void submitReply("hold", "hold")}
						oncancel={() => replyDraft.close()}
						focusOnMount={!virtualized}
						collapsible
					/>
				</div>
			{/snippet}
		</ThreadReplies>
	{/if}

	{#if confirmingDelete}
		<div
			class="thread-delete-bar flex items-center gap-2 py-1 pr-1 pl-3 text-callout text-text"
		>
			<span>Delete this thread and its replies? This cannot be undone.</span>
			<span class="flex-1"></span>
			<Button
				size="sm"
				variant="ghost"
				onclick={() => {
					confirmingDelete = false;
				}}
				>Cancel</Button
			>
			<Button size="sm" variant="danger" onclick={() => ondelete(thread.id)}
				>Delete</Button
			>
		</div>
	{/if}
</article>

{#snippet headerContent()}
	{#if rangeLabel && onjumpstart}
		<span class="pointer-events-auto">
			<Button
				size="base"
				variant="ghost"
				tabindex={0}
				tooltip="Show the start of this range"
				onclick={onjumpstart}
				onpointerenter={() => onpreviewrange?.(true)}
				onpointerleave={(event) =>
					onpreviewrange?.(event.currentTarget.matches(":focus-visible"))}
				onfocus={() => onpreviewrange?.(true)}
				onblur={(event) =>
					onpreviewrange?.(event.currentTarget.matches(":hover"))}
			>
				<ArrowUp size={14} class="text-info" aria-hidden="true" />
				<span class="font-medium text-text-strong">{rangeLabel}</span>
			</Button>
		</span>
	{:else if rangeLabel}
		<span class="comment-card-range">{rangeLabel}</span>
	{/if}
	<span class="thread-state-chip contents"
		><StatePill state={thread.state} /></span
	>
	{#if unread}
		<UnreadMark>Unread</UnreadMark>
	{/if}
	{#if variant === "inline"}
		{#if location !== null && !rangeLabel}
			<span class="comment-card-range pointer-events-auto" title={locationTitle}
				>{inlineLocation}</span
			>
		{/if}
		{#if !rangeLabel}
			<span
				class="pointer-events-auto shrink-0 font-mono text-small text-text-subtle"
				title="Review {thread.review_id}"
				>{thread.review_id}</span
			>
		{/if}
	{:else if scoped}
		<span
			class="comment-card-scope inline-flex shrink-0 items-stretch self-stretch whitespace-nowrap text-small text-text-muted"
			title={location !== null && onjump ? locationTitle : undefined}
			class:pointer-events-auto={location !== null && onjump !== undefined}
		>
			{#if location !== null && onjump}
				<LinkButton
					tone="muted"
					disabled={orphaned || !jumpable}
					onclick={() => onjump?.(thread)}
					>{@render scopeContent()}</LinkButton
				>
			{:else}
				{@render scopeContent()}
			{/if}
		</span>
	{:else if location !== null}
		<span
			class="comment-card-fileref min-w-0 truncate font-mono text-small"
			class:comment-card-fileref-dim={orphaned}
			class:pointer-events-auto={jumpable && onjump}
		>
			{#if jumpable && onjump}
				<LinkButton aria-label="Jump to code" onclick={() => onjump?.(thread)}
					>{@render fileref()}</LinkButton
				>
			{:else}
				{@render fileref()}
			{/if}
		</span>
	{/if}
	{#if thread.stale}
		<span class="thread-stale-chip contents"><StatePill state="stale" /></span>
	{/if}
	{#if orphanReason}
		<span
			class="orphan-badge pointer-events-auto contents"
			title="{orphanReason}. Jump to code is unavailable."
			><StatePill state="orphaned" reason={orphanReason} /></span
		>
	{/if}
	{@render rangeSwitcher?.()}
	{#if collapsed}
		<span
			class="min-w-0 flex-1 truncate text-callout text-text-subtle"
			class:line-through={thread.state === "dismissed"}
			>{peek}</span
		>
	{:else}
		<span class="flex-1"></span>
	{/if}
	{#if lastChange}
		<span class="shrink-0 whitespace-nowrap text-small text-text-subtle"
			><span
				class="font-semibold"
				class:text-accent-alt={lastChange.channel === "agent"}
				class:text-text-muted={lastChange.channel === "human"}
				>{lastChange.channel === "agent" ? "Agent" : "You"}</span
			>
			{CHANGE_TEXT[lastChange.state]}
			·
			{compactLabel(lastChange.created_at, currentMinute())}</span
		>
	{:else if collapsed}
		{#if thread.replies.length > 0}
			<span class="shrink-0 whitespace-nowrap text-small text-text-subtle"
				>{thread.replies.length}
				{thread.replies.length === 1 ? "reply" : "replies"}</span
			>
		{/if}
	{/if}
	<fieldset
		class="ml-auto flex min-w-auto items-center gap-1 pointer-events-auto"
		aria-label="Thread actions"
	>
		{#each stateActions as action (action.next)}
			<Button
				size="sm"
				variant={action.variant}
				{...action.hint}
				onclick={(e) =>
					singleClick(e, () =>
						setThreadState(repoPath, thread.id, action.next),
					)}
			>
				{#if action.next === "done"}
					<Check size={12} aria-hidden="true" />
				{/if}
				{action.label}
			</Button>
		{/each}
	</fieldset>
{/snippet}

{#snippet fileref()}
	{#if location !== null}
		<span class="fileref-dir">{locationDir}</span
		><span class="fileref-name">{locationName}</span
		><span class="fileref-range">{locationRange}</span>
	{/if}
{/snippet}

{#snippet scopeContent()}
	<span
		class="inline-flex h-full items-center gap-1"
		class:font-mono={location !== null && !wholeFile}
	>
		{#if location === null}
			<GitCommitHorizontal size={12} aria-hidden="true" />Whole commit
		{:else}
			{#if wholeFile}
				<FileText size={12} aria-hidden="true" />
			{/if}
			{scopeLabel}
		{/if}
	</span>
{/snippet}

<style>
.comment-card {
	display: flex;
	flex-direction: column;
	border: 1px solid var(--color-border);
	border-radius: var(--radius);
	background: var(--color-comment-card-bg);
	overflow: hidden;
	/* Own the typography so the card renders identically regardless of the
       host's inherited font: the inline diff host and the review panel pass
       different defaults. */
	font-family: var(--font-sans);
	font-size: var(--text-callout);
}
/* The card takes the focus only to hold the keys, and the cursor edge is what
   shows them where they are. */
.comment-card:focus {
	outline: none;
}
.comment-card-cursor {
	border-color: var(--color-border-strong);
}
.comment-card-range {
	flex-shrink: 0;
	color: var(--color-text);
	font-family: var(--font-mono);
	font-size: var(--text-small);
	line-height: var(--text-small--line-height);
	font-weight: var(--weight-medium);
}

.comment-card-inline {
	width: 100%;
}
.comment-card-header {
	display: flex;
	min-height: var(--control-h);
	min-width: 0;
	background: var(--color-comment-card-header-bg);
}
.comment-card-attached {
	border-inline-start-width: 2px;
	border-start-start-radius: 0;
}
.comment-card-attached:focus-visible {
	outline: 2px solid var(--color-accent);
	outline-offset: -2px;
}
.comment-card-open .comment-card-header {
	box-shadow: var(--shadow-hairline);
}
/* A settled thread recedes: its header drops the tint an open one carries. */
.comment-card-resolved .comment-card-header {
	background: transparent;
}

.fileref-dir {
	color: var(--color-text-muted);
}
.fileref-name {
	color: var(--color-text-strong);
	font-weight: var(--weight-medium);
}
.fileref-range {
	color: var(--color-accent);
}
/* Orphan de-emphasis via a solid dim color, not opacity-on-text (which would
     composite the glyph toward the card and drop it below AAA). */
.comment-card-fileref-dim .fileref-dir,
.comment-card-fileref-dim .fileref-name,
.comment-card-fileref-dim .fileref-range {
	color: var(--color-text-subtle);
}

/* The saved excerpt: one line per row, cut with an ellipsis rather than
     wrapped, so it reads as the code it was. */
.comment-card-diff {
	font-family: var(--font-mono);
	font-size: var(--text-small);
	line-height: var(--leading-code);
	background: var(--color-bg);
	box-shadow: var(--shadow-hairline);
}
.diff-line {
	display: grid;
	grid-template-columns: calc(10 * var(--u)) calc(3 * var(--u)) minmax(0, 1fr);
}
.diff-line-add {
	background: var(--color-diff-add-bg);
}
.diff-line-del {
	background: var(--color-diff-delete-bg);
}
.diff-number {
	padding-right: var(--space-2);
	text-align: right;
	color: var(--color-text-subtle);
}
.diff-gutter {
	color: var(--color-text-subtle);
}
.diff-line-add .diff-gutter {
	color: var(--color-diff-add);
}
.diff-line-del .diff-gutter {
	color: var(--color-diff-delete);
}
.diff-content {
	display: flex;
	padding-right: var(--space-3);
	white-space: pre;
	overflow: hidden;
	color: var(--color-diff-text);
}
.diff-code {
	min-width: 0;
	overflow: hidden;
	text-overflow: ellipsis;
}
/* The line's break, drawn as a tab wider than the card. A selection that runs
   on past a line paints it to the excerpt's right edge, a blank line all the
   way across, and the cut keeps the ellipsis on the code before it. */
.line-end {
	flex: 1 1 0;
	min-width: 0;
	tab-size: var(--code-tab-stop);
}
.comment-card-diff-dim .diff-content {
	color: var(--color-text-subtle);
}

.comment-card-text {
	color: var(--color-text-strong);
	font-size: var(--text-body);
	line-height: var(--leading-prose);
	overflow-wrap: anywhere;
}
.comment-card-dismissed .comment-card-text {
	color: var(--color-text-subtle);
}

/* Under the replies: the reply field, then the state actions on the same line
   while the field rests, and on their own line once it opens to write. */
.thread-reply-composer {
	box-shadow: inset 0 1px 0 var(--color-border);
}
/* The field keeps room to type in, and the actions wrap under it in a pane too
   narrow for both. */
.thread-reply-composer > :global(.comment-editor) {
	flex: 1 1 calc(40 * var(--u));
}
.thread-reply-composer > :global(.comment-editor-open) {
	flex-basis: 100%;
}

.thread-delete-bar {
	background: var(--color-danger-bg);
	box-shadow: inset 0 1px 0 var(--color-border);
}
</style>
