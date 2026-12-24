import { FakeIntersectionObserver } from "../../../src/__tests__/helpers/fake-intersection-observer.js";
import type { FakeMenu } from "../fakes/menu.js";
import { waitFor } from "../harness/wait.js";
import {
	accessibleName,
	enabledControl,
	enabledIn,
	openContextMenu,
	textIn,
	textOf,
	typeInto,
	visible,
	visibleElement,
	writeVisible,
} from "./dom.js";

const CARD = ".comment-card";
const FILE_REF = ".comment-card-fileref";
/** A card in the diff names only its lines; their tooltip names the file too. */
const RANGE = ".comment-card-range";
/** A card in the review panel names only its lines; their tag's tooltip names
 *  the file too, in the same form a card elsewhere spells out. */
const SCOPE = ".comment-card-scope";
const STATE_CHIP = ".thread-state-chip";
const CARD_ACTION =
	'[aria-label="Thread actions"] button, .thread-message-actions button';
const ORPHAN_BADGE = ".orphan-badge";
const STALE_CHIP = ".thread-stale-chip";
const EXCERPT_LINE = ".comment-card-diff .diff-content";
const PENDING_PILL = ".pill-pending";
const MARK_DONE = "Mark done";
const DISMISS = "Dismiss";
const JUMP_TO_CODE = `[aria-label="Jump to code"], ${SCOPE} button`;
const DIFF_PATH = '[data-testid="diff-path"]';
const REPLY_TEXT = 'textarea[aria-label="Reply"]';
const REPLY_BODY = ".thread-reply-text";
const ROOT_EDIT_TEXT = 'textarea[aria-label="Edit comment"]';
const REPLY_EDIT_TEXT = 'textarea[aria-label="Edit reply"]';

/** The review threads on screen, in the diff or in the review panel. */
export class ThreadCardsDriver {
	constructor(private readonly settled: () => Promise<void>) {}

	/** The id each thread card stands for, topmost first: what the CLI names a
	 *  thread by. */
	ids(): string[] {
		return cards().map((card) => {
			const id = card.dataset.threadId;
			if (id === undefined) throw new Error("a thread card names no thread");
			return id;
		});
	}

	/** The file each thread card is anchored to, topmost first. */
	locations(): string[] {
		return cards().map(locationOf);
	}

	/** What each thread card's scope in the review panel says it covers,
	 *  topmost first: its lines, or the whole file. */
	scopes(): string[] {
		return cards().map((card) => textIn(card, SCOPE));
	}

	/** The pinned code the topmost thread card shows, line by line. For a
	 *  current-file thread this is the block the backend read at submit, which is
	 *  what tells a test whether the selected line numbers named the block the
	 *  user was looking at. */
	excerpt(): string[] {
		const lines = cards()[0]?.querySelectorAll<HTMLElement>(EXCERPT_LINE) ?? [];

		return Array.from(lines).map(textOf);
	}

	/** The state each thread card shows, topmost first, as the wire names it. */
	states(): string[] {
		return cards().map(stateOf);
	}

	/** The visible stale marker each thread card carries, empty while fresh. */
	staleMarkers(): string[] {
		return cards().map((card) => textIn(card, STALE_CHIP).toLowerCase());
	}

	/** The missing-code reason shown on each thread card, topmost first. */
	orphanBadges(): string[] {
		return cards().map((card) => textIn(card, ORPHAN_BADGE));
	}

	/** How many comments and replies on the visible cards are marked Pending. */
	pendingCount(): number {
		return cards().flatMap((card) =>
			Array.from(card.querySelectorAll(PENDING_PILL)),
		).length;
	}

	/** What the topmost thread card offers the user. */
	actions(): string[] {
		const card = cards()[0];
		if (!card) return [];

		return Array.from(card.querySelectorAll<HTMLElement>(CARD_ACTION)).map(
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

	/** Dismisses the thread anchored at `fileRef` and waits for its saved state. */
	async dismiss(fileRef: string): Promise<void> {
		const button = await waitFor(`Dismiss on ${fileRef}`, () =>
			enabledIn(cardFor(fileRef), DISMISS),
		);
		button.click();
		await waitFor(`${fileRef} to become dismissed`, () => {
			const card = cardFor(fileRef);
			return card && stateOf(card) === "dismissed" ? true : null;
		});
	}

	/** Leaves the panel for the first visible thread's diff, and waits until
	 *  the application has come to rest on it. */
	async jumpToCode(): Promise<void> {
		const button = await waitFor("the thread's jump to code", () =>
			enabledControl(JUMP_TO_CODE),
		);
		button.click();
		await this.settled();
		// Visible, since the diff stays mounted, hidden, under the review panel.
		await waitFor("the thread's diff", () =>
			visibleElement(DIFF_PATH) ? true : null,
		);
	}

	/** Scrolls the reply reading `text` into the panel's view. jsdom lays
	 *  nothing out, so this is the report the browser would make once it did:
	 *  the reply and the card around it both show. */
	async bringReplyIntoView(text: string): Promise<void> {
		const body = await waitFor(
			`the reply reading ${text}`,
			() =>
				cards()
					.flatMap((card) =>
						Array.from(card.querySelectorAll<HTMLElement>(REPLY_BODY)),
					)
					.find((reply) => textOf(reply) === text) ?? null,
		);
		const reply = body.closest("li");
		if (!reply) throw new Error(`the reply reading ${text} is in no list`);
		const card = reply.closest<HTMLElement>(CARD);
		if (!card) throw new Error(`the reply reading ${text} is in no card`);

		FakeIntersectionObserver.enter(card);
		FakeIntersectionObserver.enter(reply);
	}

	/** Types an unsent reply on the first visible thread. */
	async writeReply(text: string): Promise<void> {
		const field = await waitFor(
			"the thread reply composer",
			() => cards()[0]?.querySelector<HTMLTextAreaElement>(REPLY_TEXT) ?? null,
		);
		typeInto(field, text);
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
		return Array.from(
			cards()[0]?.querySelectorAll<HTMLElement>(REPLY_BODY) ?? [],
		).map(textOf);
	}

	commentLinks(): string[] {
		return Array.from(cards()[0]?.querySelectorAll("a") ?? []).map(textOf);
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
				Array.from(cards()[0]?.querySelectorAll("a") ?? []).find(
					(link) => textOf(link) === hash,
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
}

/** The thread cards on screen, topmost first. */
function cards(): HTMLElement[] {
	return Array.from(document.querySelectorAll<HTMLElement>(CARD)).filter(
		visible,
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
