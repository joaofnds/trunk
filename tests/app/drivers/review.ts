import { FakeIntersectionObserver } from "../../../src/__tests__/helpers/fake-intersection-observer.js";
import {
	THREAD_PRESETS,
	type ThreadPreset,
} from "../../../src/lib/review-filter.js";
import type { FakeMenu } from "../fakes/menu.js";
import { waitFor } from "../harness/wait.js";
import {
	type CommentBadge,
	commentBadgeIn,
	enabledButton,
	firstMatching,
	openContextMenu,
} from "./dom.js";

const PRESETS =
	'section[aria-label="Review threads"] > header fieldset button[aria-pressed]';
const SHOW_THREADS = '[aria-label="Show review threads"]';
const REVIEW = '[aria-label="Review"]';
const VIEW_BADGE = '[aria-label$="review comments in this view"]';
const HUNK_TOOLBAR = ".hunk-toolbar";
const COMMENT = "Comment";
const COMMENT_FILE = 'button[aria-label="Comment File"]';
const COMPOSER_TEXT = '.comment-composer textarea[aria-label="Comment"]';
const SUBMIT = '[data-testid="comment-submit"]';
const CARD = ".comment-card";
const FILE_REF = ".comment-card-fileref";
/** A card in the diff names only its lines; their tooltip names the file too. */
const RANGE = ".comment-card-range";
/** A card in the review panel names only its lines; their tag's tooltip names
 *  the file too, in the same form a card elsewhere spells out. */
const SCOPE = ".comment-card-scope";
const STATE_CHIP = ".thread-state-chip";
const CARD_ACTION =
	'[aria-label="Thread actions"] button, .thread-message button[aria-label$=" comment"]';
const ORPHAN_BADGE = ".orphan-badge";
const STALE_CHIP = ".thread-stale-chip";
const EXCERPT_LINE = ".comment-card-diff .diff-content";
const COPY = /^Copy \d+ (?:shown )?threads?$/;
const HOLD = "Start a batch";
const SEND = /^Send (?:all )?\d+$/;
const SEND_POPOVER = "dialog[aria-labelledby]";
const PENDING_PILL = ".pill-pending";
const SHOW_ALL = "Show all";
const MARK_DONE = "Mark done";
const DISMISS = "Dismiss";
const COMMENT_ON_FILE = "Comment on a file…";
const FINDER_INPUT = '[aria-label="Find a tracked file to comment on"]';
const FINDER_LIST = '[aria-label="Tracked files"]';
const FINDER_ROW = `${FINDER_LIST} [role="option"]`;
const SELECTABLE_LINE = "[data-gutter-grip]";
const JUMP_TO_CODE = `[aria-label="Jump to code"], ${SCOPE} button`;
const DIFF_PATH = '[data-testid="diff-path"]';
const REPLY_TEXT = 'textarea[aria-label="Reply"]';
const REPLY_BODY = ".thread-reply-text";
const ROOT_EDIT_TEXT = 'textarea[aria-label="Edit comment"]';
const REPLY_EDIT_TEXT = 'textarea[aria-label="Edit reply"]';
const COMMIT_NOTES = ".commit-notes";
const PANEL = 'section[aria-label="Review threads"]';
const PANEL_HEADER = 'section[aria-label="Review threads"] > header';
const UNREAD_DOT = ".unread-dot";
const ACTIVE_REVIEW_RADIO =
	'nav[aria-label="Reviews"] button[aria-label^="Active review "][aria-pressed="true"]';
const NEW_REVIEW = 'nav[aria-label="Reviews"] [aria-label="New review"]';
const COMMIT_NOTE_TEXT = 'textarea[placeholder="Leave a note on this commit…"]';

function presetLabel(preset: ThreadPreset): string {
	const found = THREAD_PRESETS.find((candidate) => candidate.id === preset);
	if (!found) throw new Error(`no preset ${preset}`);
	return found.label;
}

function presetButton(preset: ThreadPreset): HTMLElement | null {
	const label = presetLabel(preset);
	return firstMatching(PRESETS, (text) => text.startsWith(label));
}

/**
 * A review, from the comment that creates it to the doc it renders. Every
 * gesture waits for its control to be enabled before clicking: the composer's
 * Submit is dead until the text is non-empty, and Copy until one of its threads is unresolved. jsdom dispatches no click on a disabled
 * button, so a gesture issued early does nothing, quietly.
 */
export class ReviewDriver {
	constructor(private readonly settled: () => Promise<void>) {}

	/** Hides every review thread from the toolbar's threads toggle and waits
	 *  for its visible effect. */
	async hideThreads(observePresentation: () => boolean): Promise<void> {
		const toggle = await waitFor("the review threads toggle", () =>
			enabled('[aria-label="Hide review threads"]'),
		);
		toggle.click();

		await waitFor("the review threads to hide", () =>
			document.querySelector(SHOW_THREADS) && observePresentation()
				? true
				: null,
		);
	}

	/** Shows the review threads again from the toolbar's threads toggle, which
	 *  restores the threads the panel showed before, and waits for its visible
	 *  effect. */
	async showThreads(observePresentation: () => boolean): Promise<void> {
		const toggle = await waitFor("the review threads toggle", () =>
			enabled(SHOW_THREADS),
		);
		toggle.click();

		await waitFor("the review threads to show", () =>
			!document.querySelector(SHOW_THREADS) && observePresentation()
				? true
				: null,
		);
	}

	/** Presses one of the review panel's presets, which needs the panel open
	 *  on a review with threads, and waits for its visible effect. */
	async pickPreset(
		preset: ThreadPreset,
		observePresentation: () => boolean,
	): Promise<void> {
		const label = presetLabel(preset);
		const button = await waitFor(`the ${label} preset`, () =>
			presetButton(preset),
		);
		button.click();

		await waitFor(`the ${label} preset to show`, () =>
			this.preset() === preset && observePresentation() ? true : null,
		);
	}

	/** Presses the panel's Show all, which shows every thread again, and waits
	 *  for its All preset to be pressed. */
	async showAll(): Promise<void> {
		const button = await waitFor("the panel's Show all", () =>
			enabledButton(SHOW_ALL),
		);
		button.click();

		await waitFor("the All preset to show", () =>
			this.preset() === "all" ? true : null,
		);
	}

	/** "none" while the toolbar hides every thread, otherwise the preset the
	 *  panel shows, or null when it shows a mix no preset holds or is not
	 *  mounted. */
	preset(): ThreadPreset | "none" | null {
		if (document.querySelector(SHOW_THREADS)) return "none";
		const pressed = THREAD_PRESETS.find(
			(candidate) =>
				presetButton(candidate.id)?.getAttribute("aria-pressed") === "true",
		);
		return pressed?.id ?? null;
	}

	/** Comments the hunk at `ordinal`, topmost first. With no line selection this
	 *  is the whole-hunk affordance. */
	async commentOnHunk(ordinal: number): Promise<void> {
		const button = await waitFor(`${COMMENT} on hunk ${ordinal}`, () =>
			enabledIn(toolbars()[ordinal], COMMENT),
		);

		button.click();
	}

	/** Comments the entire file from the diff toolbar. */
	async commentOnFile(): Promise<void> {
		const button = await waitFor("the Comment File affordance", () =>
			enabled(COMMENT_FILE),
		);

		button.click();
	}

	/** Clicks the gutter of the 1-based `lineno`-th selectable line in the pane,
	 *  which is the gesture that arms the full-file Comment affordance. */
	async selectLine(lineno: number): Promise<void> {
		const gutter = await waitFor(`line ${lineno} in the pane`, () => {
			const lines = [
				...document.querySelectorAll<HTMLElement>(SELECTABLE_LINE),
			];
			return lines[lineno - 1] ?? null;
		});

		gutter.dispatchEvent(new MouseEvent("mousedown", { bubbles: true }));
		gutter.dispatchEvent(new MouseEvent("mouseup", { bubbles: true }));
		gutter.dispatchEvent(new MouseEvent("click", { bubbles: true }));
	}

	/** Selects the visible new-side gutter whose displayed line number matches. */
	async selectNewLine(lineno: number): Promise<void> {
		const gutter = await waitFor(
			`new line ${lineno} in the pane`,
			() =>
				[...document.querySelectorAll<HTMLElement>(SELECTABLE_LINE)].find(
					(line) =>
						line
							.querySelectorAll<HTMLElement>(".gutter-num")[1]
							?.textContent?.trim() === String(lineno),
				) ?? null,
		);

		gutter.dispatchEvent(new MouseEvent("mousedown", { bubbles: true }));
		gutter.dispatchEvent(new MouseEvent("mouseup", { bubbles: true }));
		gutter.dispatchEvent(new MouseEvent("click", { bubbles: true }));
	}

	/** Presses the Comment affordance the line selection arms. */
	async commentOnSelection(): Promise<void> {
		const button = await waitFor("the full-file Comment affordance", () => {
			const action = selectionCommentButton();
			return action?.disabled === false ? action : null;
		});

		button.click();
	}

	/** Whether the current full-file line selection has armed its Comment action. */
	canCommentOnSelection(): boolean {
		return selectionCommentButton()?.disabled === false;
	}

	/** Whether the full-file Comment action is visible, including when disabled. */
	showsCommentOnSelection(): boolean {
		return selectionCommentButton() !== null;
	}

	/** Types into the open composer. */
	async write(text: string): Promise<void> {
		const field = await waitFor("the open composer", () =>
			visibleElement<HTMLTextAreaElement>(COMPOSER_TEXT),
		);

		field.value = text;
		field.dispatchEvent(new Event("input", { bubbles: true }));
	}

	/** The visible composer's unsent text and captured line range. A comment on
	 *  the whole file names the file and keeps its lines in the heading's title. */
	composerDraft(): { text: string; range: string } | null {
		const field = visibleElement<HTMLTextAreaElement>(COMPOSER_TEXT);
		const composer = field?.closest<HTMLElement>(".comment-composer");
		const lines = composer?.querySelector<HTMLElement>(
			".composer-preview [title]",
		)?.title;
		return field && composer
			? {
					text: field.value,
					range: lines ?? textIn(composer, ".composer-preview"),
				}
			: null;
	}

	showsRangeExtensionHint(): boolean {
		return (
			document
				.querySelector(".comment-composer .comment-editor-hint")
				?.textContent?.includes("click a line number to extend") ?? false
		);
	}

	composerInSourceRow(): boolean {
		return (
			document.querySelector(
				".inline-composer-row .comment-composer, .composer-row .comment-composer, .split-composer-row .comment-composer",
			) !== null
		);
	}

	/** Where the visible composer says its comment will land. */
	composerLanding(): string | null {
		const composer = visibleElement<HTMLElement>(".comment-composer");
		return composer ? textIn(composer, ".composer-landing") : null;
	}

	/** What the review panel says about a read of its review still running or
	 *  failed, or null when it says neither. */
	readNotice(): string | null {
		const notice = document.querySelector<HTMLElement>(
			`${PANEL} [role="status"], ${PANEL} [role="alert"]`,
		);
		return notice?.textContent?.trim() ?? null;
	}

	/** The id of the review the panel marks active, or null when none is. */
	activeReviewId(): string | null {
		const radio = document.querySelector<HTMLElement>(ACTIVE_REVIEW_RADIO);
		const label = radio?.getAttribute("aria-label");
		return label ? label.slice("Active review ".length) : null;
	}

	/** Types an unsent reply on the first visible thread. */
	async writeReply(text: string): Promise<void> {
		const field = await waitFor(
			"the thread reply composer",
			() => cards()[0]?.querySelector<HTMLTextAreaElement>(REPLY_TEXT) ?? null,
		);
		field.value = text;
		field.dispatchEvent(new Event("input", { bubbles: true }));
	}

	replyDraft(): string | null {
		return (
			cards()[0]?.querySelector<HTMLTextAreaElement>(REPLY_TEXT)?.value ?? null
		);
	}

	/** Sends the typed reply the way the field takes it: Cmd+Enter. */
	async submitReply(): Promise<void> {
		const field = await waitFor("an enabled reply field", () => {
			const input = cards()[0]?.querySelector<HTMLTextAreaElement>(REPLY_TEXT);
			return input && !input.disabled ? input : null;
		});
		field.dispatchEvent(
			new KeyboardEvent("keydown", {
				key: "Enter",
				metaKey: true,
				bubbles: true,
			}),
		);
	}

	replies(): string[] {
		return [
			...(cards()[0]?.querySelectorAll<HTMLElement>(REPLY_BODY) ?? []),
		].map(collapse);
	}

	commentLinks(): string[] {
		return [...(cards()[0]?.querySelectorAll("a") ?? [])].map(collapse);
	}

	async openCommitLink(hash: string): Promise<void> {
		const link = await this.commitLink(hash);
		link.click();
	}

	async commitLinkMenu(hash: string, menu: FakeMenu): Promise<void> {
		await openContextMenu(await this.commitLink(hash), menu, hash);
	}

	private async commitLink(hash: string): Promise<HTMLAnchorElement> {
		return waitFor(
			`a link on commit hash ${hash}`,
			() =>
				[...(cards()[0]?.querySelectorAll("a") ?? [])].find(
					(link) => collapse(link) === hash,
				) ?? null,
		);
	}

	async startRootEdit(): Promise<void> {
		const button = await waitFor("the root comment edit control", () =>
			enabledIn(cards()[0], "Edit comment"),
		);
		button.click();
		await waitFor("the root comment editor", () =>
			visibleElement<HTMLTextAreaElement>(ROOT_EDIT_TEXT),
		);
	}

	async writeRootEdit(text: string): Promise<void> {
		await writeVisible(ROOT_EDIT_TEXT, text, "the root comment editor");
	}

	rootEditDraft(): string | null {
		return visibleElement<HTMLTextAreaElement>(ROOT_EDIT_TEXT)?.value ?? null;
	}

	async saveRootEdit(): Promise<void> {
		const editor = await waitFor("the root comment editor", () =>
			visibleElement<HTMLTextAreaElement>(ROOT_EDIT_TEXT),
		);
		const button = await waitFor("the root comment save control", () =>
			enabledIn(editor.closest<HTMLElement>(".comment-editor"), "Save"),
		);
		button.click();
	}

	async startReplyEdit(): Promise<void> {
		const button = await waitFor("the reply edit control", () =>
			enabledIn(cards()[0], "Edit reply"),
		);
		button.click();
		await waitFor("the reply editor", () =>
			visibleElement<HTMLTextAreaElement>(REPLY_EDIT_TEXT),
		);
	}

	async writeReplyEdit(text: string): Promise<void> {
		await writeVisible(REPLY_EDIT_TEXT, text, "the reply editor");
	}

	replyEditDraft(): string | null {
		return visibleElement<HTMLTextAreaElement>(REPLY_EDIT_TEXT)?.value ?? null;
	}

	async saveReplyEdit(): Promise<void> {
		const editor = await waitFor("the reply editor", () =>
			visibleElement<HTMLTextAreaElement>(REPLY_EDIT_TEXT),
		);
		const button = await waitFor("the reply edit save control", () =>
			enabledIn(editor.closest<HTMLElement>(".thread-reply"), "Save"),
		);
		button.click();
	}

	async startCommitNote(): Promise<void> {
		const notes = await waitFor("the focused commit notes", () =>
			visibleElement<HTMLElement>(COMMIT_NOTES),
		);
		const button = await waitFor("the add-note control", () =>
			enabledIn(notes, "Add note"),
		);
		button.click();
		await waitFor("the commit note editor", () =>
			visibleElement<HTMLTextAreaElement>(COMMIT_NOTE_TEXT),
		);
	}

	async writeCommitNote(text: string): Promise<void> {
		await writeVisible(COMMIT_NOTE_TEXT, text, "the commit note editor");
	}

	commitNoteDraft(): string | null {
		return visibleElement<HTMLTextAreaElement>(COMMIT_NOTE_TEXT)?.value ?? null;
	}

	async saveCommitNote(): Promise<void> {
		const editor = await waitFor("the commit note editor", () =>
			visibleElement<HTMLTextAreaElement>(COMMIT_NOTE_TEXT),
		);
		const button = await waitFor("the commit note save control", () =>
			enabledIn(editor.closest<HTMLElement>(".add-note-composer"), "Add note"),
		);
		button.click();
	}

	/** Leaves the panel for the first visible thread's diff, and waits until
	 *  the application has come to rest on it. */
	async jumpToThread(): Promise<void> {
		const button = await waitFor("the thread's jump to code", () =>
			enabled(JUMP_TO_CODE),
		);
		button.click();
		await this.settled();
		// Visible, since the diff stays mounted, hidden, under the review panel.
		await waitFor("the thread's diff", () =>
			visibleElement(DIFF_PATH) ? true : null,
		);
	}

	/** Presses the history of what the panel's first thread comments on, from
	 *  the comment's own actions, named for its lines or for its whole file. */
	async historyOfThread(name: "Line history" | "File history"): Promise<void> {
		const button = await waitFor(`the thread's ${name}`, () =>
			enabled(`${PANEL} ${CARD} button[aria-label="${name}"]`),
		);
		button.click();
	}

	/** Dismisses the thread anchored at `fileRef` and waits for its saved state. */
	async dismissThread(fileRef: string): Promise<void> {
		const button = await waitFor(`Dismiss on ${fileRef}`, () =>
			enabledIn(cardFor(fileRef), DISMISS),
		);
		button.click();
		await waitFor(`${fileRef} to become dismissed`, () => {
			const card = cardFor(fileRef);
			return card && stateOf(card) === "dismissed" ? true : null;
		});
	}

	/** Submits the composer, which is what sends the comment. */
	async submit(): Promise<void> {
		const button = await waitFor("an enabled submit button", () =>
			enabled(SUBMIT),
		);

		button.click();
	}

	/** Holds the composer's comment in a new batch instead of sending it. */
	async holdInBatch(): Promise<void> {
		const button = await waitFor("an enabled hold button", () =>
			enabledButton(HOLD),
		);

		button.click();
	}

	/** How many comments and replies on the visible cards are marked Pending. */
	pendingCount(): number {
		return cards().flatMap((card) => [...card.querySelectorAll(PENDING_PILL)])
			.length;
	}

	/** The header's Send N, which reads null while the review holds nothing. */
	sendLabel(): string | null {
		return (
			firstMatching("button", (text) => SEND.test(text))?.textContent?.trim() ??
			null
		);
	}

	/** Sends the held batch: the header's Send N opens a popover that says
	 *  what sending does, and its own Send is the press that sends. Resolves
	 *  once the header stops offering Send N, which it does only once nothing
	 *  is held. */
	async send(): Promise<void> {
		const button = await waitFor("an enabled send button", () => {
			const found = firstMatching("button", (text) => SEND.test(text));
			return found instanceof HTMLButtonElement && !found.disabled
				? found
				: null;
		});

		button.click();

		const confirm = await waitFor("the send popover", () =>
			enabledIn(document.querySelector<HTMLElement>(SEND_POPOVER), "Send"),
		);

		confirm.click();

		await waitFor("the batch to send", () =>
			this.sendLabel() === null ? true : null,
		);
	}

	/** Presses the toolbar's Review button, swapping the center pane to the
	 *  review panel. */
	async openPanel(): Promise<void> {
		const button = await waitFor("the review button", () => enabled(REVIEW));

		button.click();
		await waitFor("the review panel to open", () =>
			button.getAttribute("aria-pressed") === "true" ? true : null,
		);
	}

	/** Starts a new review from the panel's review column, which makes it the
	 *  active one, and returns its id. */
	async newReview(): Promise<string> {
		const before = this.activeReviewId();
		const button = await waitFor("the new review button", () =>
			enabled(NEW_REVIEW),
		);
		button.click();
		return waitFor("the new review to become active", () => {
			const active = this.activeReviewId();
			return active !== null && active !== before ? active : null;
		});
	}

	/** Picks a review in the panel's review column, so the panel shows it. */
	async showReview(id: string): Promise<void> {
		const button = await waitFor(`review ${id} in the review column`, () =>
			enabled(`nav[aria-label="Reviews"] [aria-label="Show review ${id}"]`),
		);

		button.click();
	}

	/** Closes the review panel and returns to the repository layout. */
	async closePanel(): Promise<void> {
		const button = await waitFor("the review button", () => enabled(REVIEW));
		button.click();
		await waitFor("the review panel to close", () =>
			cards().length === 0 ? true : null,
		);
	}

	/** Opens the file finder from the review panel header. */
	async openFileFinder(): Promise<void> {
		const button = await waitFor("the comment-on-a-file button", () =>
			enabledButton(COMMENT_ON_FILE),
		);

		button.click();
	}

	/** Types into the open finder, which narrows its list. */
	async findFile(query: string): Promise<void> {
		const field = await waitFor("the open file finder", () =>
			document.querySelector<HTMLInputElement>(FINDER_INPUT),
		);

		field.value = query;
		field.dispatchEvent(new Event("input", { bubbles: true }));
	}

	/** Accessible option names, best match first, including change and comment indicators. */
	finderRows(): string[] {
		return [...document.querySelectorAll<HTMLElement>(FINDER_ROW)].map(
			(row) => row.getAttribute("aria-label") ?? "",
		);
	}

	finderVisible(): boolean {
		return document.querySelector(FINDER_INPUT) !== null;
	}

	finderScrollTop(): number {
		return document.querySelector(FINDER_LIST)?.scrollTop ?? 0;
	}

	async pressFinderKey(key: "PageDown" | "Enter"): Promise<void> {
		const field = await waitFor("the focused finder field", () =>
			document.querySelector<HTMLInputElement>(`${FINDER_INPUT}:focus`),
		);
		field.dispatchEvent(
			new KeyboardEvent("keydown", { key, bubbles: true, cancelable: true }),
		);
	}

	finderBadge(): CommentBadge | null {
		return commentBadgeIn(document.querySelector(FINDER_LIST));
	}

	/** Opens the finder's topmost row, which is the one enter would take. */
	async openTopFinderRow(): Promise<void> {
		const row = await waitFor("a finder row", () => {
			const first = document.querySelector<HTMLButtonElement>(FINDER_ROW);
			return first && !first.disabled ? first : null;
		});

		row.click();
	}

	/** The id each thread card stands for, topmost first: what the CLI names a
	 *  thread by. */
	threadIds(): string[] {
		return cards().map((card) => {
			const id = card.dataset.threadId;
			if (id === undefined) throw new Error("a thread card names no thread");
			return id;
		});
	}

	/** What the panel's header says about unread threads, or null when it says
	 *  nothing. */
	unreadSummary(): string | null {
		const dot = document.querySelector(`${PANEL_HEADER} ${UNREAD_DOT}`);

		return dot?.parentElement ? collapse(dot.parentElement) : null;
	}

	/** Scrolls the reply reading `text` into the panel's view. jsdom lays
	 *  nothing out, so this is the report the browser would make once it did:
	 *  the reply and the card around it both show. */
	async bringReplyIntoView(text: string): Promise<void> {
		const body = await waitFor(
			`the reply reading ${text}`,
			() =>
				cards()
					.flatMap((card) => [
						...card.querySelectorAll<HTMLElement>(REPLY_BODY),
					])
					.find((reply) => collapse(reply) === text) ?? null,
		);
		const reply = body.closest("li");
		if (!reply) throw new Error(`the reply reading ${text} is in no list`);
		const card = reply.closest<HTMLElement>(CARD);
		if (!card) throw new Error(`the reply reading ${text} is in no card`);

		FakeIntersectionObserver.enter(card);
		FakeIntersectionObserver.enter(reply);
	}

	/** The file each thread card is anchored to, topmost first. */
	threads(): string[] {
		return cards().map(locationOf);
	}

	/** What each thread card's scope in the review panel says it covers,
	 *  topmost first: its lines, or the whole file. */
	threadScopes(): string[] {
		return cards().map((card) => textIn(card, SCOPE));
	}

	/** The pinned code the topmost thread card shows, line by line. For a
	 *  current-file thread this is the block the backend read at submit, which is
	 *  what tells a test whether the selected line numbers named the block the
	 *  user was looking at. */
	threadExcerpt(): string[] {
		const lines = cards()[0]?.querySelectorAll<HTMLElement>(EXCERPT_LINE) ?? [];

		return [...lines].map(collapse);
	}

	/** The missing-code reason shown on each thread card, topmost first. */
	orphanBadges(): string[] {
		return cards().map((card) => textIn(card, ORPHAN_BADGE));
	}

	/** The visible stale marker each thread card carries, empty while fresh. */
	staleMarkers(): string[] {
		return cards().map((card) => textIn(card, STALE_CHIP).toLowerCase());
	}

	/** The state each thread card shows, topmost first, as the wire names it. */
	states(): string[] {
		return cards().map(stateOf);
	}

	/** Reads the badge on the Review button, or null when the count is hidden. */
	reviewBadgeCount(): number | null {
		const badge = document.querySelector<HTMLElement>(
			`${REVIEW} .toolbar-badge`,
		);
		if (!badge) return null;

		const value = collapse(badge);
		if (!value) return null;

		const count = Number(value);
		return Number.isFinite(count) ? count : null;
	}

	/** The semantic tone on the Review toolbar count pill. */
	reviewBadgeTone(): string | null {
		const badge = document.querySelector<HTMLElement>(
			`${REVIEW} .toolbar-badge`,
		);
		return (
			[...(badge?.classList ?? [])]
				.find((name) => name.startsWith("tone-"))
				?.slice("tone-".length) ?? null
		);
	}

	/** The count on the toolbar pill for comments in the current diff. */
	viewBadgeCount(): number | null {
		const badge = document.querySelector<HTMLElement>(VIEW_BADGE);
		const count = Number(badge?.textContent?.trim());
		return badge && Number.isFinite(count) ? count : null;
	}

	/** The semantic tone on the current-diff toolbar pill. */
	viewBadgeTone(): string | null {
		const badge = document.querySelector<HTMLElement>(VIEW_BADGE);
		return (
			[...(badge?.classList ?? [])]
				.find((name) => name.startsWith("tone-"))
				?.slice("tone-".length) ?? null
		);
	}

	/** What the topmost thread card offers the user. */
	actions(): string[] {
		const card = cards()[0];
		if (!card) return [];

		return [...card.querySelectorAll<HTMLElement>(CARD_ACTION)].map(
			accessibleName,
		);
	}

	/** Takes the topmost thread to `done`, the gesture only a human has. */
	async markDone(): Promise<void> {
		const button = await waitFor(`${MARK_DONE} on the topmost thread`, () =>
			enabledIn(cards()[0], MARK_DONE),
		);

		button.click();
	}

	/** The header's Copy: off while the panel shows no thread, and absent when
	 *  no review header is on screen. */
	copyState(): "absent" | "disabled" | "enabled" {
		const button = firstMatching("button", (text) => COPY.test(text));
		if (!(button instanceof HTMLButtonElement)) return "absent";

		return button.disabled ? "disabled" : "enabled";
	}

	/** Copies the review doc, which is what renders it. */
	async copyDoc(): Promise<void> {
		const button = await waitFor("an enabled copy button", () =>
			firstMatching("button:enabled", (text) => COPY.test(text)),
		);

		button.click();
	}
}

function toolbars(): HTMLElement[] {
	return [...document.querySelectorAll<HTMLElement>(HUNK_TOOLBAR)];
}

/** Cards in the review surface's current interaction window. */
function cards(): HTMLElement[] {
	return [...document.querySelectorAll<HTMLElement>(CARD)].filter((card) =>
		visible(card),
	);
}

/** The state a card shows, as the wire names it. */
function stateOf(card: HTMLElement): string {
	return textIn(card, STATE_CHIP).toLowerCase();
}

function cardFor(fileRef: string): HTMLElement | undefined {
	return cards().find((card) => locationOf(card) === fileRef);
}

function locationOf(card: HTMLElement): string {
	return (
		textIn(card, FILE_REF) ||
		card.querySelector<HTMLElement>(SCOPE)?.title ||
		card.querySelector<HTMLElement>(RANGE)?.title ||
		""
	);
}

function visible(element: HTMLElement): boolean {
	for (
		let node: HTMLElement | null = element;
		node;
		node = node.parentElement
	) {
		const style = getComputedStyle(node);
		if (
			node.hidden ||
			node.inert ||
			style.display === "none" ||
			style.visibility === "hidden"
		) {
			return false;
		}
	}
	return true;
}

function visibleElement<T extends HTMLElement>(selector: string): T | null {
	return [...document.querySelectorAll<T>(selector)].find(visible) ?? null;
}

function selectionCommentButton(): HTMLButtonElement | null {
	return (
		[...document.querySelectorAll("button")].find(
			(button) =>
				/^Comment on \d+ lines?$/.test(collapse(button)) && visible(button),
		) ?? null
	);
}

function textIn(card: HTMLElement, selector: string): string {
	const node = card.querySelector(selector);

	return node ? collapse(node) : "";
}

function enabled(selector: string): HTMLButtonElement | null {
	const control = visibleElement<HTMLButtonElement>(selector);

	return control && !control.disabled ? control : null;
}

function enabledIn(
	container: HTMLElement | null | undefined,
	label: string,
): HTMLButtonElement | null {
	if (!container) return null;

	const action = [...container.querySelectorAll("button")].find((button) =>
		accessibleName(button).startsWith(label),
	);

	return action && !action.disabled ? action : null;
}

/** What a control is called: its aria-label, or its text when it has none,
 *  so an icon-only action reads by the name a screen reader gives it. */
function accessibleName(control: Element): string {
	return control.getAttribute("aria-label") ?? collapse(control);
}

function collapse(node: Element): string {
	return (node.textContent ?? "").replace(/\s+/g, " ").trim();
}

async function writeVisible(
	selector: string,
	text: string,
	description: string,
): Promise<void> {
	const field = await waitFor(description, () =>
		visibleElement<HTMLTextAreaElement>(selector),
	);
	field.value = text;
	field.dispatchEvent(new Event("input", { bubbles: true }));
}
