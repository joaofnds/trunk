import { LINE_CODE } from "../../../src/__tests__/helpers/diff-parts.js";
import { FakeIntersectionObserver } from "../../../src/__tests__/helpers/fake-intersection-observer.js";
import { textOf } from "../../../src/__tests__/helpers/shown-text.js";
import {
	EXCERPT,
	MESSAGE_ACTIONS,
	PENDING_PILL,
	REPLY_BODY,
	THREAD_CARD,
	THREAD_ENTRY,
	THREAD_FILE,
	THREAD_LINES,
	THREAD_MESSAGE,
	THREAD_ORPHANED,
	THREAD_SCOPE,
	THREAD_STALE,
	THREAD_STATE,
} from "../../../src/__tests__/helpers/thread-parts.js";
import type { FakeMenu } from "../fakes/menu.js";
import { waitFor } from "../harness/wait.js";
import {
	accessibleName,
	enabledControl,
	enabledIn,
	openContextMenu,
	textIn,
	typeInto,
	visible,
	visibleElement,
	writeVisible,
} from "./dom.js";

const CARD_ACTION = `[aria-label="Thread actions"] button, ${MESSAGE_ACTIONS} button`;
const EXCERPT_LINE = `${EXCERPT} ${LINE_CODE}`;
const MARK_DONE = "Mark done";
const DISMISS = "Dismiss";
const JUMP_TO_CODE = `[aria-label="Jump to code"], ${THREAD_SCOPE} button`;
const DIFF_PATH = '[data-testid="diff-path"]';
const REPLY_TEXT = 'textarea[aria-label="Reply"]';
const ROOT_EDIT_TEXT = 'textarea[aria-label="Edit comment"]';
const REPLY_EDIT_TEXT = 'textarea[aria-label="Edit reply"]';

export class ThreadCardsDriver {
	constructor(private readonly settled: () => Promise<void>) {}

	ids(): string[] {
		return cards().map((card) => {
			const id = card.dataset.threadId;
			if (id === undefined) throw new Error("a thread card names no thread");

			return id;
		});
	}

	locations(): string[] {
		return cards().map(locationOf);
	}

	scopes(): string[] {
		return cards().map((card) => textIn(card, THREAD_SCOPE));
	}

	excerpt(): string[] {
		const lines = cards()[0]?.querySelectorAll<HTMLElement>(EXCERPT_LINE) ?? [];

		return Array.from(lines).map(textOf);
	}

	states(): string[] {
		return cards().map(stateOf);
	}

	staleMarkers(): string[] {
		return cards().map((card) => textIn(card, THREAD_STALE).toLowerCase());
	}

	orphanBadges(): string[] {
		return cards().map((card) => textIn(card, THREAD_ORPHANED));
	}

	pendingCount(): number {
		return cards().flatMap((card) =>
			Array.from(card.querySelectorAll(PENDING_PILL)),
		).length;
	}

	actions(): string[] {
		const card = cards()[0];
		if (!card) return [];

		return Array.from(card.querySelectorAll<HTMLElement>(CARD_ACTION)).map(
			accessibleName,
		);
	}

	async markDone(): Promise<void> {
		const button = await waitFor(`${MARK_DONE} on the topmost thread`, () =>
			enabledIn(cards()[0], MARK_DONE),
		);

		button.click();
	}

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

		const card = reply.closest<HTMLElement>(THREAD_CARD);
		if (!card) throw new Error(`the reply reading ${text} is in no card`);

		FakeIntersectionObserver.enter(card);
		FakeIntersectionObserver.enter(reply);
	}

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
			enabledIn(editor.closest<HTMLElement>(THREAD_MESSAGE), "Save"),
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
			enabledIn(editor.closest<HTMLElement>(THREAD_ENTRY), "Save"),
		);
		button.click();
	}
}

function cards(): HTMLElement[] {
	return Array.from(document.querySelectorAll<HTMLElement>(THREAD_CARD)).filter(
		visible,
	);
}

function stateOf(card: HTMLElement): string {
	return textIn(card, THREAD_STATE).toLowerCase();
}

function cardFor(fileRef: string): HTMLElement | undefined {
	return cards().find((card) => locationOf(card) === fileRef);
}

function locationOf(card: HTMLElement): string {
	return (
		textIn(card, THREAD_FILE) ||
		card.querySelector<HTMLElement>(THREAD_SCOPE)?.dataset.tooltip ||
		card.querySelector<HTMLElement>(THREAD_LINES)?.dataset.tooltip ||
		""
	);
}
